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
        Self { registry, organization }
    }

    pub(crate) fn execute(&self, key: &str, action: &Value) -> io::Result<Value> {
        let kind = Task::field(action, "type", 32)?;
        if matches!(kind, "list_tasks" | "read_task" | "delegate_task" | "update_task") {
            return TaskAdministration::new(self.registry, self.organization).execute(key, action);
        }

        if !matches!(kind, "list_collaborators" | "list_messages" | "read_message" | "send_message" | "reply_message") {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "Unknown communication operation"));
        }
        let directory = self.registry.authorized_directory(key, self.organization, kind)?;

        match kind {
            "list_collaborators" => {
                let offset = Self::offset(action)?;
                let entries = self.registry.colleagues(self.organization)?.into_iter()
                    .skip(offset).take(10).collect::<Vec<_>>();
                Ok(json!({ "offset": offset, "collaborators": entries }))
            }
            "list_messages" => Mailbox::open(&directory)?.list(Self::offset(action)?),
            "read_message" => Mailbox::open(&directory)?.read(Task::field(action, "id", 64)?),
            "send_message" => self.send(key, kind,
                Task::field(action, "recipient", 128)?,
                Task::field(action, "subject", 160)?,
                Task::field(action, "content", 4096)?,
                MessageKind::Message, None),
            "reply_message" => {
                let id = Task::field(action, "id", 64)?;
                let (recipient, subject) = Mailbox::open(&directory)?.reply_target(id)?;
                self.send(key, kind, &recipient, &subject,
                    Task::field(action, "content", 4096)?, MessageKind::Reply, Some(id.to_owned()))
            }
            _ => Err(io::Error::new(io::ErrorKind::InvalidInput, "Unknown communication operation")),
        }
    }

    fn send(&self, key: &str, permission: &str, recipient: &str, subject: &str, content: &str, kind: MessageKind, reply_to: Option<String>) -> io::Result<Value> {
        let target = self.registry.colleague_directory(recipient, self.organization)?;
        let message = Message::new(key, recipient, subject, content, kind, reply_to)?;
        self.registry.authorized_directory(key, self.organization, permission)?;
        Mailbox::open(&target)?.deliver(message)
    }

    fn offset(action: &Value) -> io::Result<usize> {
        match action.get("offset") {
            None => Ok(0),
            Some(value) => {
                let offset = value.as_u64().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Invalid offset"))?;
                usize::try_from(offset).map_err(io::Error::other)
            }
        }
    }
}
