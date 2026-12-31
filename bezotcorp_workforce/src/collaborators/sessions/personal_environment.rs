use std::{collections::BTreeSet, io};
use std::path::Path;

use serde_json::{json, Value};

use crate::collaborators::{
    AccessSnapshot, CommunicationOperations, EmploymentState, Environment, HumanResources, LongTermMemory,
    Mailbox, ProfessionalSelfService, Registry, TaskAdministration, ToolRequests, WorkingMemory,
};
use crate::invalid_input::invalid_input;
use crate::tools::{ToolCatalog, WebPage, WebQuery};

/// Everyday tools of a collaborator working for one organization.
///
/// Cognitive state belongs to `directory`; professional resources remain
/// in `professional`, independently of what the collaborator remembers.
pub(crate) struct PersonalEnvironment<'a, E> {
    inner: E,
    directory: &'a Path,
    professional: &'a Path,
    registry: &'a Registry,
    key: &'a str,
    mailbox: Mailbox,
    memory: WorkingMemory,
    long_term_memory: LongTermMemory,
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

        let memory = WorkingMemory::load(directory)?;
        let long_term_memory = LongTermMemory::load(directory)?;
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
}

impl<E: Environment> Environment
    for PersonalEnvironment<'_, E>
{
    fn context(&self, access: &AccessSnapshot, scope: &BTreeSet<String>) -> io::Result<Value> {
        let allows = |name: &str| scope.contains(name);
        let inbox = if allows("list_messages") { self.mailbox.context()? } else { Value::Null };

        let employment_state = EmploymentState::load(self.directory)?;
        let professional_workspace = if employment_state.is_working() {
            self.inner.context(access, scope)?
        } else {
            Value::Null
        };

        let working_memory = self.memory.context(scope)?;

        let mut tool_requests = access.context();

        if allows("list_tool_requests") {
            tool_requests["requests"] =
                ToolRequests::load(self.directory)?.page(self.directory, access.organization_id(), 0)?;
        }

        let employment =
            employment_state.professional_context();

        let human_resources =
            if allows("list_hr_requests") { self.human_resources()?.context()? } else { Value::Null };

        let tasks = if allows("list_tasks") { TaskAdministration::new(self.registry, access.organization_id()).execute(
            self.key,
            &json!({
                "type": "list_tasks"
            }),
        )? } else { Value::Null };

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
            "requestable_tool_names": ToolCatalog::combined().permission_names(),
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
        scope: &BTreeSet<String>,
        checkpoint: &dyn Fn() -> io::Result<()>,
    ) -> io::Result<Value> {
        let name = Self::field(&action, "type")?;

        match name {
            "list_notes" | "read_note" | "create_note" | "update_note" | "delete_note" => {
                self.memory.execute(self.directory, &action)
            }

            name if ToolCatalog::is_professional_self_service(name) => {
                checkpoint()?;
                ProfessionalSelfService::new(self.registry, access.organization_id()).execute(self.key, &action)
            }

            "set_work_status" => EmploymentState::change(
                self.directory,
                Self::field(&action, "status")?,
                Self::field(&action, "reason")?,
            ),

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

            "list_collaborators" | "list_messages" | "read_message"
            | "delegate_task" | "list_tasks" | "read_task" | "update_task" => {
                checkpoint()?;
                CommunicationOperations::new(self.registry, access.organization_id()).execute(self.key, &action)
            }

            "send_message" | "reply_message" => {
                if self.sent_messages >= 20 {
                    return Err(io::Error::other("Session messaging budget reached"));
                }
                checkpoint()?;
                let result = CommunicationOperations::new(self.registry, access.organization_id()).execute(self.key, &action)?;
                self.sent_messages += 1;
                Ok(result)
            }

            _ => self.inner.execute(action, access, scope, checkpoint),
        }
    }

    fn observe(&mut self, result: &Value, scope: &BTreeSet<String>) -> io::Result<()> {
        self.long_term_memory
            .observe(result, self.directory, scope)
    }

    fn finish(
        &mut self,
        model: &str,
        persona: &str,
        scope: &BTreeSet<String>,
        checkpoint: &dyn Fn() -> io::Result<()>,
    ) -> io::Result<()> {
        checkpoint()?;
        self.inner.finish(model, persona, scope, checkpoint)
    }
}
