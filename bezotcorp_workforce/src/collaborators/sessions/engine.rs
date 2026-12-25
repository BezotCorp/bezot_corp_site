use std::io;
use std::path::Path;

use serde_json::json;

use bezotcorp_site_common::today_yyyy_mm_dd;

use crate::collaborators::sessions::result_history::ResultHistory;
use crate::collaborators::{
    Decision, Environment, Experience, ResourcePolicy, SessionAuthority, SessionBudget,
};

const MAXIMUM_STEPS: usize = 32;

pub(crate) struct Engine<'a> {
    model: &'a str,
    persona: &'a str,
    directory: &'a Path,
    professional: &'a Path,
    authority: &'a SessionAuthority<'a>,
}

impl<'a> Engine<'a> {
    pub(crate) fn new(
        model: &'a str,
        persona: &'a str,
        directory: &'a Path,
        professional: &'a Path,
        authority: &'a SessionAuthority<'a>,
    ) -> Self {
        Self {
            model,
            persona,
            directory,
            professional,
            authority,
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

            let (access, employment, tools) = self.authority.current()?;

            let context = json!({
                "date": today_yyyy_mm_dd(),
                "organization_id": access.organization_id(),
                "professional": access.professional(),
                "employment": employment.context(),
                "experience": {
                    "personal": Experience::personal_context(self.directory)?,
                    "professional": Experience::context(self.professional)?,
                },
                "remaining_seconds": budget.remaining().as_secs(),
                "workspace": environment.context(&access)?,
                "recent_results": recent_results,
            });

            let decision =
                Decision::request(self.model, self.persona, &context, &tools.descriptions())?;

            let (_, action) = decision.into_parts();

            if budget.is_exhausted() {
                break;
            }

            if action["type"] == "finish_session" {
                break;
            }

            // Rights may have changed while inference was running: they are
            // verified again, never taken from what built the prompt.
            let result = self.authority.perform(environment, action)?;

            if let Err(error) = environment.observe(&result) {
                eprintln!("memory observation failed: {error}");
            }

            recent_results.remember(result)?;
        }

        environment.finish(self.model, self.persona)
    }
}
