use std::io;

use bezotcorp_common_graph::NodeId;
use serde_json::{Value, json};

use crate::collaborators::{Mailbox, Message, MessageKind, Registry, Task, TaskAdministration};

/// One professional communication boundary for any kind of collaborator.
/// Callers establish identity; this layer checks current graph permissions.
pub(crate) struct CommunicationOperations<'a> {
    registry: &'a Registry,
    organization: NodeId,
}

impl<'a> CommunicationOperations<'a> {
    pub(crate) fn new(registry: &'a Registry, organization: NodeId) -> Self {
        Self {
            registry,
            organization,
        }
    }

    pub(crate) fn execute(&self, key: &str, action: &Value) -> io::Result<Value> {
        let kind = Task::field(action, "type", 32)?;
        if matches!(
            kind,
            "list_tasks" | "read_task" | "delegate_task" | "update_task"
        ) {
            return TaskAdministration::new(self.registry, self.organization).execute(key, action);
        }

        if !matches!(
            kind,
            "list_collaborators"
                | "list_messages"
                | "read_message"
                | "send_message"
                | "reply_message"
        ) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Unknown communication operation",
            ));
        }
        let directory = self
            .registry
            .authorized_directory(key, self.organization, kind)?;

        match kind {
            "list_collaborators" => {
                let offset = Self::offset(action)?;
                let entries = self
                    .registry
                    .colleagues(self.organization)?
                    .into_iter()
                    .skip(offset)
                    .take(10)
                    .collect::<Vec<_>>();
                Ok(json!({ "offset": offset, "collaborators": entries }))
            }
            "list_messages" => Mailbox::open(&directory)?.list(Self::offset(action)?),
            "read_message" => Mailbox::open(&directory)?.read(Task::field(action, "id", 64)?),
            "send_message" | "reply_message" => {
                let (recipient, subject, message_kind, reply_to) = if kind == "send_message" {
                    (
                        Task::field(action, "recipient", 128)?.to_owned(),
                        Task::field(action, "subject", 160)?.to_owned(),
                        MessageKind::Message,
                        None,
                    )
                } else {
                    let id = Task::field(action, "id", 64)?;
                    let (recipient, subject) = Mailbox::open(&directory)?.reply_target(id)?;
                    (recipient, subject, MessageKind::Reply, Some(id.to_owned()))
                };

                let content = Task::field(action, "content", 4096)?;
                let target = self
                    .registry
                    .colleague_directory(&recipient, self.organization)?;

                let message =
                    Message::new(key, &recipient, &subject, content, message_kind, reply_to)?;

                self.registry
                    .authorized_directory(key, self.organization, kind)?;

                Mailbox::open(&target)?.deliver(message)
            }
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Unknown communication operation",
            )),
        }
    }

    fn offset(action: &Value) -> io::Result<usize> {
        match action.get("offset") {
            None => Ok(0),
            Some(value) => {
                let offset = value
                    .as_u64()
                    .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Invalid offset"))?;
                usize::try_from(offset).map_err(io::Error::other)
            }
        }
    }
}
