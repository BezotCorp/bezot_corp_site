use std::io;
use std::path::Path;

use bezotcorp_common_graph::NodeId;
use serde_json::{json, Value};

use bezotcorp_site_common::today_yyyy_mm_dd;

use crate::collaborators::{
    AccessSnapshot, EmploymentState, Environment, Experience, HumanResources, LongTermMemory,
    Mailbox, Message, MessageKind, Registry, TaskAdministration, ToolRequests, WorkingMemory,
};
use crate::invalid_input::invalid_input;
use crate::tools::{ToolCatalog, WebPage, WebQuery};

/// Everyday tools of a collaborator working for one organization.
///
/// What a session writes goes to `professional`, the directory held in that
/// organization. The notes and memories of the personal directory follow the
/// collaborator everywhere: a session reads them and never changes them, so
/// that they carry nothing from one organization to another.
pub(crate) struct PersonalEnvironment<'a, E> {
    inner: E,
    directory: &'a Path,
    professional: &'a Path,
    registry: &'a Registry,
    key: &'a str,
    mailbox: Mailbox,
    memory: WorkingMemory,
    long_term_memory: LongTermMemory,
    personal_notes: WorkingMemory,
    personal_memory: LongTermMemory,
    sent_messages: usize,
}

impl<'a, E: Environment> PersonalEnvironment<'a, E> {
    pub(crate) fn open(
        inner: E,
        directory: &'a Path,
        professional: &'a Path,
        registry: &'a Registry,
        key: &'a str,
    ) -> io::Result<Self> {
        if registry.directory(key)?.canonicalize()? != directory.canonicalize()? {
            return Err(io::Error::other("Collaborator registry mismatch"));
        }

        let memory = WorkingMemory::load(professional)?;
        let long_term_memory = LongTermMemory::load(professional)?;
        let personal_notes = WorkingMemory::load(directory)?;
        let personal_memory = LongTermMemory::load(directory)?;
        let mailbox = Mailbox::open(professional)?;

        Ok(Self {
            inner,
            directory,
            professional,
            registry,
            key,
            mailbox,
            memory,
            long_term_memory,
            personal_notes,
            personal_memory,
            sent_messages: 0,
        })
    }

    fn human_resources(&self) -> io::Result<HumanResources> {
        HumanResources::open(self.professional)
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

    fn read_note(&self, id: &str) -> io::Result<Value> {
        match self.memory.read(id) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                self.personal_notes.read(id)
            }
            result => result,
        }
    }

    fn require_professional_note(&self, id: &str) -> io::Result<()> {
        if self.personal_notes.read(id).is_ok() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Personal notes cannot be changed while working for an organization",
            ));
        }

        Ok(())
    }

    fn send(
        &mut self,
        organization: NodeId,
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

        let directory = self
            .registry
            .colleague_directory(recipient, organization)?;

        let message = Message::new(
            self.key,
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
        if let Err(error) = self.memory.save(self.professional) {
            self.memory =
                WorkingMemory::load(self.professional)?;

            return Err(error);
        }

        Ok(result)
    }
}

impl<E: Environment> Environment
    for PersonalEnvironment<'_, E>
{
    fn context(&self, access: &AccessSnapshot) -> io::Result<Value> {
        let inbox = self.mailbox.context()?;

        let professional_workspace = self.inner.context(access)?;

        let working_memory = self.memory.context()?;

        let mut tool_requests = access.context();

        tool_requests["requests"] =
            ToolRequests::load(self.directory)?.context(access.organization_id());

        let employment =
            EmploymentState::load(self.directory)?.context();

        let human_resources =
            self.human_resources()?.context()?;

        let tasks = TaskAdministration::new(self.registry, access.organization_id()).execute(
            self.key,
            &json!({
                "type": "list_tasks"
            }),
        )?;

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

        let personal_memory = json!({
            "notes": self.personal_notes.context()?,
            "long_term_memory": self.personal_memory.context(&memory_query)?,
        });

        Ok(json!({
            "professional_workspace": professional_workspace,
            "working_memory": working_memory,
            "long_term_memory": long_term_memory,
            "personal_memory": personal_memory,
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
        access: &AccessSnapshot,
    ) -> io::Result<Value> {
        let name = Self::field(&action, "type")?;

        match name {
            "list_notes" => {
                let offset = Self::offset(&action)?;
                let mut result = self.memory.list(offset);

                result["personal"] = self.personal_notes.list(offset);

                Ok(result)
            }

            "read_note" => {
                self.read_note(Self::field(&action, "id")?)
            }

            "create_note" => {
                let result = self.memory.create(
                    Self::field(&action, "title")?,
                    Self::field(&action, "content")?,
                )?;

                self.save_memory(result)
            }

            "update_note" => {
                self.require_professional_note(Self::field(&action, "id")?)?;

                let result = self.memory.update(
                    Self::field(&action, "id")?,
                    Self::field(&action, "title")?,
                    Self::field(&action, "content")?,
                )?;

                self.save_memory(result)
            }

            "delete_note" => {
                self.require_professional_note(Self::field(&action, "id")?)?;

                let result = self
                    .memory
                    .remove(Self::field(&action, "id")?)?;

                self.save_memory(result)
            }

            "list_tool_requests" => {
                let mut context = access.context();

                context["requests"] =
                    ToolRequests::load(self.directory)?.context(access.organization_id());

                Ok(context)
            }

            "request_tool" => ToolRequests::submit(
                self.directory,
                access.organization_id(),
                &access.effective(),
                Self::field(&action, "name")?,
                Self::field(&action, "reason")?,
            ),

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
                let offset = Self::offset(&action)?;

                let entries: Vec<_> = self
                    .registry
                    .colleagues(access.organization_id())?
                    .into_iter()
                    .skip(offset)
                    .take(10)
                    .collect();

                Ok(json!({
                    "offset": offset,
                    "collaborators": entries,
                }))
            }

            "list_messages" => {
                self.mailbox.list(Self::offset(&action)?)
            }

            "read_message" => {
                self.mailbox
                    .read(Self::field(&action, "id")?)
            }

            "delegate_task"
            | "list_tasks"
            | "read_task"
            | "update_task" => {
                TaskAdministration::new(self.registry, access.organization_id())
                    .execute(self.key, &action)
            }

            "send_message" => self.send(
                access.organization_id(),
                Self::field(&action, "recipient")?,
                Self::field(&action, "subject")?,
                Self::field(&action, "content")?,
                MessageKind::Message,
                None,
            ),

            "reply_message" => {
                let id = Self::field(&action, "id")?;

                let (recipient, subject) =
                    self.mailbox.reply_target(id)?;

                self.send(
                    access.organization_id(),
                    &recipient,
                    &subject,
                    Self::field(&action, "content")?,
                    MessageKind::Reply,
                    Some(id.to_string()),
                )
            }

            _ => self.inner.execute(action, access),
        }
    }

    fn observe(&mut self, result: &Value) -> io::Result<()> {
        self.long_term_memory
            .observe(result, self.professional)
    }

    fn finish(
        &mut self,
        model: &str,
        persona: &str,
    ) -> io::Result<()> {
        self.inner.finish(model, persona)?;

        if let Err(error) = self.long_term_memory.consolidate(
            self.professional,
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
