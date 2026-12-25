use std::io;

use serde_json::Value;

use crate::collaborators::{Attention, DirectoryLock, Registry, Task, TaskBoard};

pub(crate) struct TaskAdministration<'a> {
    registry: &'a Registry,
}

impl<'a> TaskAdministration<'a> {
    pub(crate) fn new(registry: &'a Registry) -> Self {
        Self { registry }
    }

    pub(crate) fn execute(&self, key: &str, action: &Value) -> io::Result<Value> {
        let kind = Task::field(action, "type", 32)?;

        let write = matches!(kind, "delegate_task" | "update_task");

        let _lock = if write {
            Some(DirectoryLock::session(self.registry.root())?)
        } else {
            None
        };

        let mut board = TaskBoard::load(self.registry.root())?;

        let result = match kind {
            "list_tasks" => {
                let offset = action["offset"].as_u64().unwrap_or(0) as usize;

                return Ok(board.list(key, offset));
            }

            "read_task" => {
                let id = Task::field(action, "id", 64)?;

                return Ok(board.read(board.position(key, id)?));
            }

            "delegate_task" => {
                let recipient = Task::field(action, "recipient", 128)?;
                let subject = Task::field(action, "subject", 160)?;
                let content = Task::field(action, "content", 4096)?;

                self.require_delegable(&board, key, recipient)?;

                if let Some(previous) = board.find_repeat(key, recipient, subject, content) {
                    return Ok(previous.to_value());
                }

                board.push(Task::delegation(key, recipient, subject, content))
            }

            "update_task" => {
                let id = Task::field(action, "id", 64)?;
                let position = board.position(key, id)?;

                board.transition(
                    position,
                    key,
                    Task::field(action, "status", 16)?,
                    Task::field(action, "report", 2048)?,
                )?
            }

            _ => return Err(io::Error::other("Invalid task operation")),
        };

        board.save(self.registry.root())?;

        if write {
            self.notify_task(kind, key, &result)?;
        }

        Ok(result)
    }

    fn require_delegable(&self, board: &TaskBoard, key: &str, recipient: &str) -> io::Result<()> {
        if self.registry.show(recipient)?["status"] != "initialized" || board.would_cycle(key, recipient) {
            return Err(io::Error::other(
                "Unavailable recipient or delegation cycle",
            ));
        }

        Ok(())
    }

    fn notify_task(&self, kind: &str, key: &str, result: &Value) -> io::Result<()> {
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

        if let Err(error) = Attention::notify(&self.registry.directory(target)?, "task", &event) {
            eprintln!("attention notification failed: {error}");
        }

        Ok(())
    }
}
