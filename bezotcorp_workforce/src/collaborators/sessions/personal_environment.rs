use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;

use serde_json::{Value, json};

use crate::collaborators::communication::{
    Mailbox, Message, MessageKind,
};
use crate::collaborators::assignment::Assignment;
use crate::collaborators::memory::{LongTermMemory, WorkingMemory};
use crate::collaborators::tool_request_store::ToolRequestStore;
use crate::collaborators::registry::Registry;
use crate::collaborators::sessions::environment::Environment;
use crate::tools::{
    available_tool_names, read_web_page, search_web,
};

pub(crate) struct PersonalEnvironment<'a, E> {
    inner: E,
    directory: &'a Path,
    registry: Option<&'a Registry>,
    key: Option<&'a str>,
    mailbox: Option<Mailbox>,
    memory: WorkingMemory,
    long_term_memory: LongTermMemory,
    sent_messages: usize,
}

impl<'a, E: Environment> PersonalEnvironment<'a, E> {
    pub(crate) fn open(
        inner: E,
        directory: &'a Path,
        registry: Option<&'a Registry>,
        key: Option<&'a str>,
    ) -> io::Result<Self> {
        let memory = WorkingMemory::load(directory)?;
        let long_term_memory = LongTermMemory::load(directory)?;
        let mailbox = match (registry, key) {
            (Some(registry), Some(key)) => {
                if registry.directory(key)?.canonicalize()?
                    != directory.canonicalize()?
                {
                    return Err(io::Error::other(
                        "Collaborator registry mismatch",
                    ));
                }

                Some(Mailbox::open(directory)?)
            }

            (None, None) => None,

            _ => {
                return Err(io::Error::other(
                    "Incomplete collaborator registration",
                ));
            }
        };

        Ok(Self {
            inner,
            directory,
            registry,
            key,
            mailbox,
            memory,
            long_term_memory,
            sent_messages: 0,
        })
    }

    fn mailbox(&self) -> io::Result<&Mailbox> {
        self.mailbox.as_ref().ok_or_else(|| {
            io::Error::other("Messaging is unavailable")
        })
    }

    fn registry(&self) -> io::Result<&Registry> {
        self.registry.ok_or_else(|| {
            io::Error::other("Registry is unavailable")
        })
    }

    fn field<'b>(
        action: &'b Value,
        name: &str,
    ) -> io::Result<&'b str> {
        action.get(name)
            .and_then(Value::as_str)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("Missing field: {name}"),
                )
            })
    }

    fn offset(action: &Value) -> io::Result<usize> {
        let offset = action.get("offset")
            .and_then(Value::as_u64)
            .unwrap_or(0);

        usize::try_from(offset).map_err(io::Error::other)
    }

    fn send(
        &mut self,
        recipient: &str,
        subject: &str,
        content: &str,
        kind: MessageKind,
        reply_to: Option<String>,
    ) -> io::Result<Value> {
        if self.sent_messages >= 20 {
            return Err(io::Error::other(
                "Session messaging budget reached",
            ));
        }

        let sender = self.key.ok_or_else(|| {
            io::Error::other("Missing sender identity")
        })?;

        let registry = self.registry()?;
        let description = registry.show(recipient)?;

        if description["status"] != "initialized" {
            return Err(io::Error::other(
                "Recipient is not initialized",
            ));
        }

        let directory = registry.directory(recipient)?;

        let message = Message::new(
            sender,
            recipient,
            subject,
            content,
            kind,
            reply_to,
        )?;

        let result = Mailbox::open(&directory)?
            .deliver(message)?;

        self.sent_messages += 1;

        Ok(result)
    }

    fn save_memory(
        &mut self,
        result: Value,
    ) -> io::Result<Value> {
        if let Err(error) = self.memory.save(self.directory) {
            self.memory = WorkingMemory::load(self.directory)?;
            return Err(error);
        }

        Ok(result)
    }
}

fn acquire_tool_lock(directory: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(directory.join("tool-administration.lock"))?;

    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(io::Error::new(
            io::ErrorKind::WouldBlock,
            "Tool administration is already in progress",
        )),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

impl<E: Environment> Environment for PersonalEnvironment<'_, E> {
    fn context(&self) -> io::Result<Value> {
        let inbox = self.mailbox.as_ref()
            .map(Mailbox::context)
            .transpose()?;

        let professional_workspace = self.inner.context()?;
        let working_memory = self.memory.context()?;
        let tool_requests =
            ToolRequestStore::load(self.directory)?.context();

        let tasks = match (self.registry, self.key) {
            (Some(team), Some(key)) => {
                team.tasks(key, &json!({
                    "type": "list_tasks"
                }))?
            }
            _ => Value::Null,
        };

        let memory_query = json!({
            "professional_workspace": &professional_workspace,
            "working_memory": &working_memory,
            "inbox": &inbox,
            "tasks": &tasks,
        });

        let long_term_memory =
            self.long_term_memory.context(&memory_query)?;

        Ok(json!({
            "professional_workspace": professional_workspace,
            "working_memory": working_memory,
            "long_term_memory": long_term_memory,
            "tool_requests": tool_requests,
            "registered_tool_names": available_tool_names()?,
            "inbox": inbox,
            "tasks": tasks,
            "collaborator_key": self.key,
        }))
    }

    fn execute(
        &mut self,
        action: Value,
    ) -> io::Result<Value> {
        let name = Self::field(&action, "type")?;

        match name {
            "list_notes" => {
                Ok(self.memory.list(Self::offset(&action)?))
            }

            "read_note" => {
                self.memory.read(Self::field(&action, "id")?)
            }

            "create_note" => {
                let result = self.memory.create(
                    Self::field(&action, "title")?,
                    Self::field(&action, "content")?,
                )?;

                self.save_memory(result)
            }

            "update_note" => {
                let result = self.memory.update(
                    Self::field(&action, "id")?,
                    Self::field(&action, "title")?,
                    Self::field(&action, "content")?,
                )?;

                self.save_memory(result)
            }

            "delete_note" => {
                let result = self.memory.remove(
                    Self::field(&action, "id")?,
                )?;

                self.save_memory(result)
            }

            "list_tool_requests" => {
                Ok(
                    ToolRequestStore::load(self.directory)?
                        .context()
                )
            }

            "request_tool" => {
                let _lock = acquire_tool_lock(self.directory)?;
                let assignment = Assignment::load(self.directory)?;
                let mut requests =
                    ToolRequestStore::load(self.directory)?;

                requests.request(
                    self.directory,
                    &assignment,
                    Self::field(&action, "name")?,
                    Self::field(&action, "reason")?,
                )
            }

            "search_web" => {
                search_web(Self::field(&action, "query")?)
            }

            "read_web_page" => {
                read_web_page(Self::field(&action, "url")?)
            }

            "list_collaborators" => {
                let team = self.registry()?.list()?;

                let offset = Self::offset(&action)?;

                let entries: Vec<_> = team["collaborators"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|entry| {
                        entry["status"] == "initialized"
                    })
                    .skip(offset)
                    .take(10)
                    .map(|entry| {
                        json!({
                            "key": entry["key"],
                            "name": entry["name"],
                            "role": entry["role"],
                            "organization": entry["organization"],
                        })
                    })
                    .collect();

                Ok(json!({
                    "offset": offset,
                    "collaborators": entries,
                }))
            }

            "list_messages" => {
                self.mailbox()?.list(Self::offset(&action)?)
            }

            "read_message" => {
                self.mailbox()?.read(
                    Self::field(&action, "id")?,
                )
            }

            "delegate_task" | "list_tasks"
            | "read_task" | "update_task" => {
                let key = self.key.ok_or_else(|| {
                    io::Error::other("Missing key")
                })?;

                self.registry()?.tasks(key, &action)
            }

            "send_message" => {
                let kind = MessageKind::Message;

                self.send(
                    Self::field(&action, "recipient")?,
                    Self::field(&action, "subject")?,
                    Self::field(&action, "content")?,
                    kind,
                    None,
                )
            }

            "reply_message" => {
                let id = Self::field(&action, "id")?;

                let (recipient, subject) =
                    self.mailbox()?.reply_target(id)?;

                self.send(
                    &recipient,
                    &subject,
                    Self::field(&action, "content")?,
                    MessageKind::Reply,
                    Some(id.to_string()),
                )
            }

            _ => self.inner.execute(action),
        }
    }

    fn observe(&mut self, result: &Value) -> io::Result<()> {
        self.long_term_memory.observe(result, self.directory)
    }

    fn finish(
        &mut self,
        model: &str,
        persona: &str,
    ) -> io::Result<()> {
        self.inner.finish(model, persona)?;

        if let Err(error) = self.long_term_memory.consolidate(
            self.directory,
            model,
            persona,
            &self.memory,
        ) {
            eprintln!("memory consolidation failed: {error}");
        }

        Ok(())
    }
}
