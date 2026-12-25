use std::io;
use std::path::Path;

use serde_json::{json, Value};

use bezotcorp_site_common::today_yyyy_mm_dd;

use crate::collaborators::{
    Assignment, DirectoryLock, EmploymentState, Environment,
    Experience, HumanResources, LongTermMemory, Mailbox, Message,
    MessageKind, Registry, TaskAdministration, ToolState, WorkingMemory,
};
use crate::invalid_input::invalid_input;
use crate::collaborators::AssignmentTransition;
use crate::tools::{ToolCatalog, WebPage, WebQuery};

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
        let long_term_memory =
            LongTermMemory::load(directory)?;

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
        self.mailbox
            .as_ref()
            .ok_or_else(|| {
                io::Error::other(
                    "Messaging is unavailable",
                )
            })
    }

    fn registry(&self) -> io::Result<&Registry> {
        self.registry.ok_or_else(|| {
            io::Error::other("Registry is unavailable")
        })
    }

    fn human_resources(&self) -> io::Result<HumanResources> {
        HumanResources::open(self.directory)
    }

    fn field<'b>(
        action: &'b Value,
        name: &str,
    ) -> io::Result<&'b str> {
        action
            .get(name)
            .and_then(Value::as_str)
            .ok_or_else(|| {
                invalid_input(format!(
                    "Missing field: {name}"
                ))
            })
    }

    fn offset(action: &Value) -> io::Result<usize> {
        let offset = action
            .get("offset")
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

        let sender = self
            .key
            .ok_or_else(|| {
                io::Error::other(
                    "Missing sender identity",
                )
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

        let result =
            Mailbox::open(&directory)?.deliver(message)?;

        self.sent_messages += 1;

        Ok(result)
    }

    fn save_memory(
        &mut self,
        result: Value,
    ) -> io::Result<Value> {
        if let Err(error) = self.memory.save(self.directory) {
            self.memory =
                WorkingMemory::load(self.directory)?;

            return Err(error);
        }

        Ok(result)
    }
}

impl<E: Environment> Environment
    for PersonalEnvironment<'_, E>
{
    fn context(&self) -> io::Result<Value> {
        let inbox =
            self.mailbox.as_ref().map(Mailbox::context).transpose()?;

        let professional_workspace =
            self.inner.context()?;

        let working_memory = self.memory.context()?;

        let _tool_lock = DirectoryLock::tool_administration(self.directory)?;
        AssignmentTransition::recover(self.directory)?;
        let assignment = Assignment::load(self.directory)?;

        let tool_requests = ToolState::load(
            self.directory,
            assignment.profile(),
        )?
        .context(assignment.profile())?;

        let employment =
            EmploymentState::load(self.directory)?.context();

        let human_resources =
            self.human_resources()?.context()?;

        let tasks = match (self.registry, self.key) {
            (Some(team), Some(key)) => TaskAdministration::new(team).execute(
                key,
                &json!({
                    "type": "list_tasks"
                }),
            )?,

            _ => Value::Null,
        };

        let memory_query = json!({
            "professional_workspace": &professional_workspace,
            "working_memory": &working_memory,
            "inbox": &inbox,
            "tasks": &tasks,
            "human_resources": &human_resources,
            "employment": &employment,
        });

        let long_term_memory =
            self.long_term_memory.context(&memory_query)?;

        Ok(json!({
            "professional_workspace": professional_workspace,
            "working_memory": working_memory,
            "long_term_memory": long_term_memory,
            "tool_requests": tool_requests,
            "registered_tool_names":
                ToolCatalog::combined().sorted_names(),
            "human_resources": human_resources,
            "employment": employment,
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
                let result = self
                    .memory
                    .remove(Self::field(&action, "id")?)?;

                self.save_memory(result)
            }

            "list_tool_requests" => {
                let assignment =
                    Assignment::load(self.directory)?;

                ToolState::load(
                    self.directory,
                    assignment.profile(),
                )?
                .context(assignment.profile())
            }

            "request_tool" => {
                let _lock =
                    DirectoryLock::tool_administration(
                        self.directory,
                    )?;

                let assignment =
                    Assignment::load(self.directory)?;

                let mut state = ToolState::load(
                    self.directory,
                    assignment.profile(),
                )?;

                state.request(
                    self.directory,
                    assignment.profile(),
                    Self::field(&action, "name")?,
                    Self::field(&action, "reason")?,
                )
            }

            "list_hr_requests" => self
                .human_resources()?
                .list(Self::offset(&action)?),

            "read_hr_request" => self
                .human_resources()?
                .read(Self::field(&action, "id")?),

            "request_hr_interview" => self
                .human_resources()?
                .request(
                    Self::field(&action, "subject")?,
                    Self::field(&action, "message")?,
                ),

            "cancel_hr_request" => self
                .human_resources()?
                .resolve(
                    Self::field(&action, "id")?,
                    "cancelled",
                    Self::field(&action, "reason")?,
                ),

            "set_work_status" => {
                let mut employment =
                    EmploymentState::load(self.directory)?;

                let status =
                    Self::field(&action, "status")?;

                let reason =
                    Self::field(&action, "reason")?;

                let result = employment.set(
                    self.directory,
                    status,
                    reason,
                )?;

                if let Err(error) =
                    (Experience::WorkStatusChanged {
                        date: today_yyyy_mm_dd(),
                        status: status.to_string(),
                        reason: reason.to_string(),
                    })
                    .record(self.directory)
                {
                    eprintln!(
                        "work status experience recording failed: {error}"
                    );
                }

                Ok(result)
            }

            "search_web" => {
                WebQuery::parse(
                    Self::field(&action, "query")?,
                )?
                .search()
            }

            "read_web_page" => Ok(
                WebPage::read(
                    Self::field(&action, "url")?,
                )?
                .to_value(),
            ),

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
                            "work_status": entry["work_status"],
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
                self.mailbox()?
                    .read(Self::field(&action, "id")?)
            }

            "delegate_task"
            | "list_tasks"
            | "read_task"
            | "update_task" => {
                let key = self.key.ok_or_else(|| {
                    io::Error::other("Missing key")
                })?;

                TaskAdministration::new(self.registry()?).execute(key, &action)
            }

            "send_message" => self.send(
                Self::field(&action, "recipient")?,
                Self::field(&action, "subject")?,
                Self::field(&action, "content")?,
                MessageKind::Message,
                None,
            ),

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
        self.long_term_memory
            .observe(result, self.directory)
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
            eprintln!(
                "memory consolidation failed: {error}"
            );
        }

        Ok(())
    }
}
