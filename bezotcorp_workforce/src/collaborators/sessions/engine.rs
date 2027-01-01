use std::io;
use std::path::Path;

use serde_json::json;

use bezotcorp_site_common::today_yyyy_mm_dd;

use crate::collaborators::sessions::result_history::ResultHistory;
use crate::collaborators::{
    Decision, Environment, Experience, Reflection, ResourcePolicy, SessionAuthority, SessionBudget,
};

const MAXIMUM_STEPS: usize = 32;

pub(crate) struct Engine<'a> {
    model: &'a str,
    persona: &'a str,
    directory: &'a Path,
    authority: &'a SessionAuthority<'a>,
}

impl<'a> Engine<'a> {
    pub(crate) fn new(
        model: &'a str,
        persona: &'a str,
        directory: &'a Path,
        _professional: &'a Path,
        authority: &'a SessionAuthority<'a>,
    ) -> Self {
        Self {
            model,
            persona,
            directory,
            authority,
        }
    }

    pub(crate) fn run(&self, environment: &mut impl Environment) -> io::Result<()> {
        let policy = ResourcePolicy::default();
        let budget = SessionBudget::new(&policy);
        let result = self.run_professional(environment, &budget);

        // Reflection is an individual operation; professional authority is
        // never required to consolidate observations already acquired.
        if !budget.is_exhausted()
            && let Err(error) = Reflection::run_locked(self.directory, self.model, self.persona)
        {
            eprintln!("memory consolidation failed: {error}");
        }

        result
    }

    fn run_professional(
        &self,
        environment: &mut impl Environment,
        budget: &SessionBudget,
    ) -> io::Result<()> {
        let mut recent_results = ResultHistory::default();

        for _ in 0..MAXIMUM_STEPS {
            if budget.is_exhausted() {
                break;
            }

            let (access, employment, tools) = self.authority.current()?;
            if tools.is_empty() {
                return Ok(());
            }

            let current_authority = SessionAuthority::stamp(&access, &employment, &tools);
            let scope = tools.names();

            let context = json!({
                "date": today_yyyy_mm_dd(),
                "session_kind": "professional",
                "organization_id": access.organization_id(),
                "professional": access.professional(),
                "employment": employment.professional_context(),
                "experience": Experience::personal_context(self.directory)?,
                "remaining_seconds": budget.remaining().as_secs(),
                "workspace": environment.context(&access, &scope)?,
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

            if action["type"] == "read_session_result" {
                let page = recent_results.read_page(&action);
                recent_results.remember(page)?;
                continue;
            }

            // Rights may have changed while inference was running: they are
            // verified again, never taken from what built the prompt.
            let Some(result) =
                self.authority
                    .perform(environment, action, &current_authority, budget)?
            else {
                continue;
            };

            if let Err(error) = environment.observe(&result, &scope) {
                eprintln!("memory observation failed: {error}");
            }

            recent_results.remember(result)?;
        }

        if budget.is_exhausted() {
            return Ok(());
        }
        let (access, employment, tools) = self.authority.current()?;
        if tools.is_empty() {
            return Ok(());
        }
        let expected = SessionAuthority::stamp(&access, &employment, &tools);
        let checkpoint = || self.authority.checkpoint(&expected, budget);

        environment.finish(self.model, self.persona, &tools.names(), &checkpoint)
    }
}
