use std::{io, path::Path};

use serde_json::{json, Value};

use bezotcorp_site_common::{today_yyyy_mm_dd, PostEditorState};

use crate::collaborators::{
    AccessSnapshot, Action, CalendarDate, ContributionRun, ContributionTarget, EditorialInstructions, Environment,
    Identity, Workspace,
};
use crate::tools::EditorialGenerator;

/// Editorial work for one organization. Drafts and missions are kept in
/// `state_directory`, the professional directory of the collaborator there.
pub(crate) struct EditorialEnvironment<'a> {
    workspace: Workspace,
    identity: &'a Identity,
    persona: &'a str,
    model: &'a str,
    personal_directory: &'a Path,
    state_directory: &'a Path,
    target: &'a ContributionTarget,
}

impl<'a> EditorialEnvironment<'a> {
    pub(crate) fn open(
        identity: &'a Identity,
        persona: &'a str,
        model: &'a str,
        personal_directory: &'a Path,
        state_directory: &'a Path,
        target: &'a ContributionTarget,
    ) -> io::Result<Self> {
        let mut workspace = Workspace::load(state_directory)?;

        workspace.recover_submission(state_directory)?;

        Ok(Self {
            workspace,
            identity,
            persona,
            model,
            personal_directory,
            state_directory,
            target,
        })
    }

    fn reload(&mut self) -> io::Result<()> {
        self.workspace = Workspace::load(self.state_directory)?;

        self.workspace.recover_submission(self.state_directory)
    }

    fn perform(&mut self, action: Action) -> io::Result<Value> {
        match action {
            Action::ListDrafts => self.workspace.inventory(),

            Action::ReadDraft { id } => {
                serde_json::to_value(self.workspace.draft(&id)?).map_err(io::Error::other)
            }

            Action::CreateDraft { instructions } => self.create_draft(&instructions),

            Action::ReviseDraft { id, instructions } => self.revise_draft(&id, &instructions),

            Action::ScheduleDraft { id, date } => self.schedule_draft(&id, &date),

            Action::UnscheduleDraft { id } => {
                self.workspace.unschedule_draft(&id)?;

                Ok(json!({
                    "draft_id": id,
                    "status": "unscheduled",
                }))
            }

            Action::AbandonDraft { id } => {
                self.workspace.abandon_draft(&id)?;

                Ok(json!({
                    "draft_id": id,
                    "status": "abandoned",
                }))
            }

            Action::SubmitDraft { id } => self.submit_draft(&id),

            Action::FinishSession => {
                Err(io::Error::other("Action is not authorized in this session"))
            }
        }
    }

    fn generate(&self, instructions: &str) -> io::Result<PostEditorState> {
        EditorialGenerator::new(
            self.target.project_root(),
            self.model,
            &self.identity.full_name(),
            Some(self.persona),
        )
        .generate(Some(instructions))
    }

    fn create_draft(&mut self, instructions: &str) -> io::Result<Value> {
        let instructions = EditorialInstructions::parse(instructions)?;
        let article = self.generate(instructions.as_str())?;
        let id = self.workspace.create_draft(article)?;

        Ok(json!({
            "draft_id": id,
            "status": "created",
        }))
    }

    fn revise_draft(&mut self, id: &str, instructions: &str) -> io::Result<Value> {
        let instructions = EditorialInstructions::parse(instructions)?;
        let draft = self.workspace.draft(id)?;

        if !draft.is_editable() {
            return Err(io::Error::other("Draft is no longer editable"));
        }

        let previous = serde_json::to_string(draft.article()).map_err(io::Error::other)?;

        let context = format!(
            "Révise ton article existant selon tes instructions.\n\
             Instructions : {}\n\
             Article existant : {previous}",
            instructions.as_str(),
        );

        let article = self.generate(&context)?;

        self.workspace.revise_draft(id, article)?;

        Ok(json!({
            "draft_id": id,
            "status": "revised",
        }))
    }

    fn schedule_draft(&mut self, id: &str, date: &str) -> io::Result<Value> {
        let date = CalendarDate::parse(date)?.into_string();

        self.workspace.schedule_draft(id, date.clone())?;

        Ok(json!({
            "draft_id": id,
            "scheduled_date": date,
        }))
    }

    fn submit_draft(&mut self, id: &str) -> io::Result<Value> {
        let draft = self.workspace.draft(id)?;

        draft.require_submittable(&today_yyyy_mm_dd())?;

        let url = ContributionRun::open(
            self.target,
            self.personal_directory,
            self.state_directory,
            self.model,
        )?
        .run(draft.article())?;

        self.workspace.record_submission(id, url.clone())?;

        Ok(json!({
            "draft_id": id,
            "status": "submitted",
            "pull_request": url,
        }))
    }
}

impl Environment for EditorialEnvironment<'_> {
    fn context(&self, _: &AccessSnapshot) -> io::Result<Value> {
        self.workspace.inventory()
    }

    fn execute(&mut self, action: Value, _: &AccessSnapshot) -> io::Result<Value> {
        let action: Action = serde_json::from_value(action).map_err(io::Error::other)?;

        let result = self.perform(action);

        match result {
            Ok(value) => {
                if let Err(error) = self.workspace.save(self.state_directory) {
                    self.reload()?;
                    return Err(error);
                }

                Ok(value)
            }

            Err(error) => {
                self.reload()?;
                Err(error)
            }
        }
    }
}
