use std::io;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use bezotcorp_site_common::{CalendarDate, invalid_data, new_uuid, today_yyyy_mm_dd};

use crate::collaborators::RecordArchive;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(transparent)]
pub(crate) struct Task {
    row: Value,
}

impl Task {
    pub(crate) fn field<'a>(value: &'a Value, key: &str, maximum: usize) -> io::Result<&'a str> {
        value[key]
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty() && text.len() <= maximum)
            .ok_or_else(|| io::Error::other(format!("Invalid {key}")))
    }

    pub(crate) fn delegation(sender: &str, recipient: &str, subject: &str, content: &str) -> Self {
        Self {
            row: json!({
                "id": new_uuid(),
                "sender": sender,
                "recipient": recipient,
                "subject": subject,
                "content": content,
                "status": "pending",
                "created": today_yyyy_mm_dd(),
            }),
        }
    }

    pub(crate) fn validate(&self) -> io::Result<()> {
        for (key, maximum) in [
            ("id", 64),
            ("sender", 128),
            ("recipient", 128),
            ("subject", 160),
            ("content", 4096),
        ] {
            if Self::field(&self.row, key, maximum)? != self.row[key].as_str().unwrap_or_default() {
                return Err(invalid_data("Noncanonical task field"));
            }
        }
        if !RecordArchive::valid_id(self.id()?) {
            return Err(invalid_data("Invalid task identifier"));
        }
        for key in ["sender", "recipient"] {
            if !Self::field(&self.row, key, 128)?.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
            }) {
                return Err(invalid_data("Invalid task participant"));
            }
        }
        if self.row["sender"] == self.row["recipient"] {
            return Err(invalid_data("A task cannot be delegated to its sender"));
        }

        let created = CalendarDate::parse(Self::field(&self.row, "created", 10)?)?;
        match self.row["status"].as_str() {
            Some("pending") => {
                if self.row.get("report").is_some() || self.row.get("updated").is_some() {
                    return Err(invalid_data("Pending task has a transition"));
                }
            }
            Some("accepted" | "declined" | "completed" | "cancelled") => {
                Self::field(&self.row, "report", 2048)?;
                if CalendarDate::parse(Self::field(&self.row, "updated", 10)?)? < created {
                    return Err(invalid_data("Task transition predates delegation"));
                }
            }
            _ => return Err(invalid_data("Invalid task status")),
        }
        Ok(())
    }

    pub(crate) fn id(&self) -> io::Result<&str> {
        Self::field(&self.row, "id", 64)
    }

    pub(crate) fn is_active(&self) -> bool {
        self.row["status"] == "pending" || self.row["status"] == "accepted"
    }

    pub(crate) fn is_visible_to(&self, key: &str) -> bool {
        self.row["sender"] == key || self.row["recipient"] == key
    }

    pub(crate) fn has_id(&self, id: &str) -> bool {
        self.row["id"] == id
    }

    pub(crate) fn is_sent_by(&self, key: &str) -> bool {
        self.row["sender"] == key
    }

    pub(crate) fn recipient(&self) -> Option<&str> {
        self.row["recipient"].as_str()
    }

    pub(crate) fn repeats(
        &self,
        sender: &str,
        recipient: &str,
        subject: &str,
        content: &str,
    ) -> bool {
        self.is_active()
            && self.row["sender"] == sender
            && self.row["recipient"] == recipient
            && self.row["subject"] == subject
            && self.row["content"] == content
    }

    pub(crate) fn summary(&self) -> Value {
        json!({
            "id": self.row["id"],
            "sender": self.row["sender"],
            "recipient": self.row["recipient"],
            "subject": self.row["subject"],
            "status": self.row["status"],
        })
    }

    pub(crate) fn to_value(&self) -> Value {
        self.row.clone()
    }

    pub(crate) fn transition(&mut self, key: &str, status: &str, report: &str) -> io::Result<()> {
        if self.row["status"] == status && self.row["report"] == report {
            let actor = if status == "cancelled" {
                "sender"
            } else {
                "recipient"
            };
            if matches!(status, "accepted" | "declined" | "completed" | "cancelled")
                && self.row[actor] == key
            {
                return Ok(());
            }
        }
        let allowed = match status {
            "accepted" | "declined" => {
                self.row["recipient"] == key && self.row["status"] == "pending"
            }

            "completed" => self.row["recipient"] == key && self.row["status"] == "accepted",

            "cancelled" => self.row["sender"] == key && self.is_active(),

            _ => false,
        };

        if !allowed {
            return Err(io::Error::other("Unauthorized task transition"));
        }

        self.row["status"] = json!(status);
        self.row["report"] = json!(report);
        self.row["updated"] = json!(today_yyyy_mm_dd());

        Ok(())
    }
}
