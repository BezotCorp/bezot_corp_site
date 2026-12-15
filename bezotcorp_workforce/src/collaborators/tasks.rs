use std::io;

use serde_json::{Value,json};

use bezotcorp_site_common::{
    new_uuid, today_yyyy_mm_dd,
};
use bezotcorp_site_filesystem::{
    Directory, File, RelativePath,
};

use crate::collaborators::{
    Registry, attention::Attention, session_lock::SessionLock,
};

fn field<'a>(
    value: &'a Value,
    key: &str,
    maximum: usize,
) -> io::Result<&'a str> {
    value[key]
        .as_str()
        .map(str::trim)
        .filter(|text| {
            !text.is_empty() && text.len() <= maximum
        })
        .ok_or_else(|| {
            io::Error::other(format!("Invalid {key}"))
        })
}

fn active(value: &Value) -> bool {
    value["status"] == "pending"
        || value["status"] == "accepted"
}

fn cycle(
    rows: &[Value],
    from: &str,
    to: &str,
) -> bool {
    let mut queue = vec![to.to_owned()];
    let mut seen = std::collections::BTreeSet::new();

    while let Some(key) = queue.pop() {
        if key == from {
            return true;
        }

        if seen.insert(key.clone()) {
            for row in rows.iter().filter(|value| {
                active(value)
                    && value["sender"] == key.as_str()
            }) {
                if let Some(next) = row["recipient"].as_str() {
                    queue.push(next.to_owned());
                }
            }
        }
    }

    false
}

fn transition(
    row: &mut Value,
    key: &str,
    status: &str,
    report: &str,
) -> io::Result<()> {
    let allowed = match status {
        "accepted" | "declined" => {
            row["recipient"] == key
                && row["status"] == "pending"
        }

        "completed" => {
            row["recipient"] == key
                && row["status"] == "accepted"
        }

        "cancelled" => {
            row["sender"] == key && active(row)
        }

        _ => false,
    };

    if !allowed {
        return Err(io::Error::other(
            "Unauthorized task transition",
        ));
    }

    row["status"] = json!(status);
    row["report"] = json!(report);
    row["updated"] = json!(today_yyyy_mm_dd());

    Ok(())
}

impl Registry {
    pub(crate) fn tasks(
        &self,
        key: &str,
        action: &Value,
    ) -> io::Result<Value> {
        let kind = field(action, "type", 32)?;

        let write = matches!(
            kind,
            "delegate_task" | "update_task"
        );

        let _lock = if write {
            Some(SessionLock::acquire(self.root())?)
        } else {
            None
        };

        let directory = Directory::open(self.root())?;
        let path = RelativePath::new("tasks.json")?;

        let mut rows: Vec<Value> =
            if directory.entry_kind(&path)?.is_some() {
                serde_json::from_slice(
                    &File::read(&directory, &path)?,
                ).map_err(io::Error::other)?
            } else {
                Vec::new()
            };

        let visible = |value: &Value| {
            value["sender"] == key
                || value["recipient"] == key
        };

        let result = match kind {
            "list_tasks" => {
                let offset = action["offset"]
                    .as_u64()
                    .unwrap_or(0) as usize;

                let items: Vec<_> = rows.iter()
                    .rev()
                    .filter(|value| visible(value))
                    .skip(offset)
                    .take(5)
                    .map(|value| {
                        json!({
                            "id": value["id"],
                            "sender": value["sender"],
                            "recipient": value["recipient"],
                            "subject": value["subject"],
                            "status": value["status"],
                        })
                    })
                    .collect();

                return Ok(json!(items));
            }

            "delegate_task" => {
                let recipient = field(
                    action,
                    "recipient",
                    128,
                )?;

                let subject = field(
                    action,
                    "subject",
                    160,
                )?;

                let content = field(
                    action,
                    "content",
                    4096,
                )?;

                if self.show(recipient)?["status"]
                    != "initialized"
                    || cycle(&rows, key, recipient)
                {
                    return Err(io::Error::other(
                        "Unavailable recipient or delegation cycle",
                    ));
                }

                if let Some(previous) = rows.iter().find(|row| {
                    active(row)
                        && row["sender"] == key
                        && row["recipient"] == recipient
                        && row["subject"] == subject
                        && row["content"] == content
                }) {
                    return Ok(previous.clone());
                }

                let row = json!({
                    "id": new_uuid(),
                    "sender": key,
                    "recipient": recipient,
                    "subject": subject,
                    "content": content,
                    "status": "pending",
                    "created": today_yyyy_mm_dd(),
                });

                rows.push(row.clone());

                row
            }

            "read_task" | "update_task" => {
                let id = field(action, "id", 64)?;

                let position = rows.iter()
                    .position(|value| {
                        visible(value)
                            && value["id"] == id
                    })
                    .ok_or_else(|| {
                        io::Error::other("Unknown task")
                    })?;

                if !write {
                    return Ok(rows[position].clone());
                }

                let mut row = rows.remove(position);

                transition(
                    &mut row,
                    key,
                    field(action, "status", 16)?,
                    field(action, "report", 2048)?,
                )?;

                rows.push(row.clone());

                row
            }

            _ => {
                return Err(io::Error::other(
                    "Invalid task operation",
                ));
            }
        };

        let bytes = serde_json::to_vec(&rows)
            .map_err(io::Error::other)?;

        if bytes.len() > 16 * 1024 * 1024 {
            return Err(io::Error::other(
                "Task storage limit",
            ));
        }

        File::replace(&directory, &path, &bytes)?;

        if matches!(kind, "delegate_task" | "update_task") {
            let id = result["id"].as_str().ok_or_else(|| {
                io::Error::other("Missing task identifier")
            })?;

            let sender = result["sender"].as_str().ok_or_else(|| {
                io::Error::other("Missing task sender")
            })?;

            let recipient = result["recipient"].as_str().ok_or_else(|| {
                io::Error::other("Missing task recipient")
            })?;

            let target = if kind == "delegate_task" {
                recipient
            } else if key == sender {
                recipient
            } else {
                sender
            };

            let status = result["status"].as_str().unwrap_or("updated");
            let event = format!("{id}:{status}");

            if let Err(error) = Attention::notify(
                &self.directory(target)?,
                "task",
                &event,
            ) {
                eprintln!("attention notification failed: {error}");
            }
        }

        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::collaborators::tasks::{
        cycle, transition,
    };

    #[test]
    fn rejects_indirect_cycle() {
        let rows = [
            json!({
                "sender": "a",
                "recipient": "b",
                "status": "accepted"
            }),
            json!({
                "sender": "b",
                "recipient": "c",
                "status": "pending"
            }),
        ];

        assert!(cycle(&rows, "c", "a"));
        assert!(!cycle(&rows, "a", "c"));
    }

    #[test]
    fn only_assignee_can_complete_accepted_work() {
        let mut row = json!({
            "sender": "a",
            "recipient": "b",
            "status": "pending"
        });

        assert!(
            transition(
                &mut row, "b", "completed", "ok"
            ).is_err()
        );

        assert!(
            transition(
                &mut row, "b", "accepted", "ok"
            ).is_ok()
        );

        assert!(
            transition(
                &mut row, "a", "completed", "ok"
            ).is_err()
        );

        assert!(
            transition(
                &mut row, "b", "completed", "ok"
            ).is_ok()
        );

        assert!(
            transition(
                &mut row, "b", "completed", "ok"
            ).is_err()
        );
    }
}
