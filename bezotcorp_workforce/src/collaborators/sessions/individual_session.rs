use std::{io, path::Path};

use bezotcorp_site_common::{invalid_data, today_yyyy_mm_dd};
use serde_json::{Value, json};

use crate::collaborators::sessions::{error_summary::ErrorSummary, result_history::ResultHistory};
use crate::collaborators::{
    Decision, DirectoryLock, EmploymentState, Experience, LongTermMemory, Persona, Reflection,
    ResourcePolicy, SessionBudget, WorkingMemory,
};
use crate::direct_contact::Client;
use crate::tools::{ToolCatalog, ToolRegistry};

const MAXIMUM_STEPS: usize = 32;

/// A model session for the individual, not a session at work. It has no
/// organization parameter, professional environment, mailbox or forge.
pub(crate) struct IndividualSession;

impl IndividualSession {
    pub(crate) fn run(directory: &Path, model: &str, contact: Option<&Client>) -> io::Result<()> {
        let lock = DirectoryLock::session(directory)?;
        let result = Self::run_locked(directory, model, contact, false);
        drop(lock);
        result
    }

    /// The caller already holds the personal session lock.
    pub(crate) fn run_locked(
        directory: &Path,
        model: &str,
        contact: Option<&Client>,
        private_notification: bool,
    ) -> io::Result<()> {
        if model.trim().is_empty() {
            return Err(invalid_data("Missing inference model"));
        }

        let persona = Persona::load(directory)?
            .ok_or_else(|| invalid_data("Missing persona"))?
            .prompt()?;
        let policy = ResourcePolicy::default();
        let budget = SessionBudget::new(&policy);
        let mut notes = WorkingMemory::load(directory)?;
        let mut memory = LongTermMemory::load(directory)?;

        let catalog = ToolCatalog::individual();
        let granted = catalog
            .names()
            .into_iter()
            .filter(|name| !Client::is_action(name) || contact.is_some())
            .collect::<Vec<_>>();
        let tools = ToolRegistry::new(catalog.into_value(), &granted)?;
        let scope = tools.names();
        let mut recent = ResultHistory::default();

        let result = (|| -> io::Result<()> {
            for _ in 0..MAXIMUM_STEPS {
                if budget.is_exhausted() {
                    break;
                }

                let mut context = json!({
                    "session_kind": "individual",
                    "private_notification_wakeup": private_notification,
                    "date": today_yyyy_mm_dd(),
                    "experience": Experience::personal_context(directory)?,
                    "employment": EmploymentState::load(directory)?.context(),
                    "working_memory": notes.context(&scope)?,
                    "recent_results": &recent,
                    "remaining_seconds": budget.remaining().as_secs(),
                });
                context["long_term_memory"] = memory.context(&context)?;

                let decision = Decision::request(model, &persona, &context, &tools.descriptions())?;
                if budget.is_exhausted() {
                    break;
                }

                let (_, action) = decision.into_parts();
                if action["type"] == "read_session_result" {
                    let page = recent.read_page(&action);
                    recent.remember(page)?;
                    continue;
                }

                let result = match tools.authorize(&action) {
                    Ok("finish_session") => break,
                    Ok(name) => {
                        let outcome = if Client::is_action(name) {
                            contact
                                .ok_or_else(|| io::Error::other("Private contact unavailable"))
                                .and_then(|client| client.execute(name, &action))
                        } else {
                            Self::execute(directory, &mut notes, name, &action)
                        };
                        match outcome {
                            Ok(value) => {
                                json!({ "action": name, "success": true, "result": value })
                            }
                            Err(error) => json!({
                                "action": name, "success": false,
                                "error": ErrorSummary::new(&error.to_string()).into_string(),
                            }),
                        }
                    }
                    Err(error) => json!({
                        "success": false,
                        "error": ErrorSummary::new(&error.to_string()).into_string(),
                    }),
                };

                if let Err(error) = memory.observe(&result, directory, &scope) {
                    eprintln!("individual observation failed: {error}");
                }
                recent.remember(result)?;
            }
            Ok(())
        })();

        if !budget.is_exhausted()
            && let Err(error) = Reflection::run_locked(directory, model, &persona)
        {
            eprintln!("individual reflection failed: {error}");
        }

        result
    }

    fn execute(
        directory: &Path,
        notes: &mut WorkingMemory,
        name: &str,
        action: &Value,
    ) -> io::Result<Value> {
        match name {
            "list_notes" | "read_note" | "create_note" | "update_note" | "delete_note" => {
                notes.execute(directory, action)
            }
            "set_work_status" => {
                let status = action["status"]
                    .as_str()
                    .ok_or_else(|| invalid_data("Missing work status"))?;
                let reason = action["reason"]
                    .as_str()
                    .ok_or_else(|| invalid_data("Missing work status reason"))?;
                EmploymentState::change(directory, status, reason)
            }
            _ => Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Not an individual action",
            )),
        }
    }
}
