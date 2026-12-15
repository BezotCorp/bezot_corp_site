use std::io;
use std::path::Path;

use serde_json::{json, Value};

use bezotcorp_site_common::today_yyyy_mm_dd;

use crate::collaborators::sessions::error_summary::ErrorSummary;
use crate::collaborators::sessions::result_history::ResultHistory;
use crate::collaborators::{
    Assignment, Decision, Environment, ResourcePolicy, SessionBudget, ToolState,
};
use crate::tools::ToolRegistry;

const MAXIMUM_STEPS: usize = 32;

pub(crate) struct Engine<'a> {
    model: &'a str,
    persona: &'a str,
    directory: &'a Path,
    catalog: &'a Value,
}

impl<'a> Engine<'a> {
    pub(crate) fn new(
        model: &'a str,
        persona: &'a str,
        directory: &'a Path,
        catalog: &'a Value,
    ) -> Self {
        Self {
            model,
            persona,
            directory,
            catalog,
        }
    }

    pub(crate) fn run(&self, environment: &mut impl Environment) -> io::Result<()> {
        let policy = ResourcePolicy::default();
        let budget = SessionBudget::new(&policy);
        let mut recent_results = ResultHistory::default();

        for _ in 0..MAXIMUM_STEPS {
            if budget.is_exhausted() {
                break;
            }

            let (assignment, registry) = self.current_registry()?;

            let available_actions = registry.descriptions();

            let context = json!({
                "date": today_yyyy_mm_dd(),
                "organization": assignment.organization(),
                "role": assignment.role(),
                "remaining_seconds": budget.remaining().as_secs(),
                "workspace": environment.context()?,
                "recent_results": recent_results,
            });

            let decision =
                Decision::request(self.model, self.persona, &context, &available_actions)?;

            let (_, action) = decision.into_parts();

            if budget.is_exhausted() {
                break;
            }

            // Permissions may have changed while inference was running.
            // Never authorize from the registry used to build the prompt.
            let (_, registry) = self.current_registry()?;

            let result = match registry.authorize(&action) {
                Ok("finish_session") => {
                    environment.finish(self.model, self.persona)?;
                    return Ok(());
                }

                Ok(name) => {
                    let name = name.to_string();

                    match environment.execute(action) {
                        Ok(value) => json!({
                            "action": name,
                            "success": true,
                            "result": value,
                        }),

                        Err(error) => json!({
                            "action": name,
                            "success": false,
                            "error": ErrorSummary::new(&error.to_string()).into_string(),
                        }),
                    }
                }

                Err(error) => json!({
                    "success": false,
                    "error": ErrorSummary::new(&error.to_string()).into_string(),
                }),
            };

            if let Err(error) = environment.observe(&result) {
                eprintln!("memory observation failed: {error}");
            }

            recent_results.remember(result)?;
        }

        environment.finish(self.model, self.persona)
    }

    fn current_registry(&self) -> io::Result<(Assignment, ToolRegistry)> {
        let assignment = Assignment::load(self.directory)?;

        let state = ToolState::load(self.directory)?;

        let definitions = self
            .catalog
            .as_array()
            .ok_or_else(|| io::Error::other("Invalid tool catalog"))?;

        let grants = state
            .granted()
            .iter()
            .filter(|name| {
                definitions
                    .iter()
                    .any(|definition| definition["type"].as_str() == Some(name.as_str()))
            })
            .cloned()
            .collect::<Vec<_>>();

        let registry = ToolRegistry::new(self.catalog.clone(), &grants)?;

        Ok((assignment, registry))
    }
}
