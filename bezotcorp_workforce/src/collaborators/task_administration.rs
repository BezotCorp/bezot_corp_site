use std::io;

use bezotcorp_common_graph::NodeId;
use serde_json::Value;

use crate::collaborators::{Attention, DirectoryLock, Registry, Task, TaskBoard};

/// Work delegated between the collaborators of one organization. Each
/// organization has its own board.
pub(crate) struct TaskAdministration<'a> {
    registry: &'a Registry,
    organization: NodeId,
}

impl<'a> TaskAdministration<'a> {
    pub(crate) fn new(registry: &'a Registry, organization: NodeId) -> Self {
        Self {
            registry,
            organization,
        }
    }

    pub(crate) fn execute(&self, key: &str, action: &Value) -> io::Result<Value> {
        let kind = Task::field(action, "type", 32)?;

        if !matches!(
            kind,
            "list_tasks" | "read_task" | "delegate_task" | "update_task"
        ) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Unknown task operation",
            ));
        }
        self.registry
            .authorized_directory(key, self.organization, kind)?;

        let root = Registry::partition(self.registry.root(), self.organization)?;

        let write = matches!(kind, "delegate_task" | "update_task");

        let lock = if write {
            Some(DirectoryLock::session(&root)?)
        } else {
            None
        };

        let mut board = TaskBoard::load(&root)?;
        if write {
            self.registry
                .authorized_directory(key, self.organization, kind)?;
            board.archive_completed(&root)?;
        }

        let (result, changed) = match kind {
            "list_tasks" => {
                let offset = match action.get("offset") {
                    None => 0,
                    Some(value) => usize::try_from(value.as_u64().ok_or_else(|| {
                        io::Error::new(io::ErrorKind::InvalidInput, "Invalid offset")
                    })?)
                    .map_err(io::Error::other)?,
                };

                return board.list(&root, key, offset);
            }

            "read_task" => {
                let id = Task::field(action, "id", 64)?;

                return Ok(board.task(&root, key, id)?.to_value());
            }

            "delegate_task" => {
                let recipient = Task::field(action, "recipient", 128)?;
                let subject = Task::field(action, "subject", 160)?;
                let content = Task::field(action, "content", 4096)?;

                self.registry
                    .colleague_directory(recipient, self.organization)?;
                if let Some(previous) = board.find_repeat(key, recipient, subject, content) {
                    let result = previous.to_value();
                    self.try_flush(&root, &mut board);

                    return Ok(result);
                }

                Self::require_delegable(&board, key, recipient)?;
                let task = Task::delegation(key, recipient, subject, content);
                task.validate()?;
                board.require_new_id(&root, task.id()?)?;
                (board.push(task), true)
            }

            "update_task" => {
                let id = Task::field(action, "id", 64)?;
                let status = Task::field(action, "status", 16)?;
                let report = Task::field(action, "report", 2048)?;
                match board.position(key, id) {
                    Ok(position) => board.transition(position, key, status, report)?,
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {
                        let mut task = board.task(&root, key, id)?;
                        let previous = task.to_value();
                        task.transition(key, status, report)?;
                        if task.to_value() != previous {
                            return Err(io::Error::other("Archived task cannot be changed"));
                        }
                        (previous, false)
                    }
                    Err(error) => return Err(error),
                }
            }

            _ => return Err(io::Error::other("Invalid task operation")),
        };

        if changed {
            let (target, event) = Self::notification(kind, key, &result)?;
            board.enqueue_notification(target, event);
            board.save(&root)?;
        }
        self.try_flush(&root, &mut board);

        drop(lock);
        Ok(result)
    }

    fn require_delegable(board: &TaskBoard, key: &str, recipient: &str) -> io::Result<()> {
        if board.would_cycle(key, recipient) {
            return Err(io::Error::other("Delegation cycle"));
        }

        Ok(())
    }

    fn notification(kind: &str, key: &str, result: &Value) -> io::Result<(String, String)> {
        let id = result["id"]
            .as_str()
            .ok_or_else(|| io::Error::other("Missing task identifier"))?;

        let sender = result["sender"]
            .as_str()
            .ok_or_else(|| io::Error::other("Missing task sender"))?;

        let recipient = result["recipient"]
            .as_str()
            .ok_or_else(|| io::Error::other("Missing task recipient"))?;

        let target = if kind == "delegate_task" || key == sender {
            recipient
        } else {
            sender
        };

        let status = result["status"].as_str().unwrap_or("updated");
        let event = format!("{id}:{status}");

        Ok((target.to_string(), event))
    }

    pub(crate) fn recover_notifications(&self) -> io::Result<()> {
        let root = Registry::partition(self.registry.root(), self.organization)?;
        let lock = DirectoryLock::session(&root)?;
        let mut board = TaskBoard::load(&root)?;
        let result = self.flush(&root, &mut board);
        drop(lock);
        result
    }

    fn try_flush(&self, root: &std::path::Path, board: &mut TaskBoard) {
        if let Err(error) = self.flush(root, board) {
            eprintln!("Task notification recovery: {error}");
        }
    }

    fn flush(&self, root: &std::path::Path, board: &mut TaskBoard) -> io::Result<()> {
        let (changed, failure) = board.deliver_notifications(|target, event| {
            let directory = self
                .registry
                .professional_directory(target, self.organization)?;
            Attention::notify(&directory, "task", event)
        });
        if changed {
            board.save(root)?;
        }
        let archived = board.archive_completed(root);
        failure.map_or(archived, Err)
    }
}
