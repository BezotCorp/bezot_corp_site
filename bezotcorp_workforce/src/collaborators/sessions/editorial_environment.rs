use std::{collections::BTreeSet, io, path::Path};

use serde_json::{Value, json};

use bezotcorp_site_common::{PostEditorState, today_yyyy_mm_dd};

use crate::collaborators::{
    AccessSnapshot, Action, CalendarDate, ContributionRun, ContributionTarget,
    EditorialInstructions, Environment, Identity, Workspace,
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

        Ok(())
    }

    fn perform(
        &mut self,
        action: Action,
        scope: &BTreeSet<String>,
        checkpoint: &dyn Fn() -> io::Result<()>,
    ) -> io::Result<Value> {
        match action {
            Action::ListDrafts => self.workspace.inventory(scope),

            Action::ReadDraft { id } => {
                serde_json::to_value(self.workspace.draft(&id, Some(scope))?)
                    .map_err(io::Error::other)
            }

            Action::CreateDraft { instructions } => {
                self.create_draft(&instructions, scope, checkpoint)
            }

            Action::ReviseDraft { id, instructions } => {
                self.revise_draft(&id, &instructions, scope, checkpoint)
            }

            Action::ScheduleDraft { id, date } => self.schedule_draft(&id, &date, scope),

            Action::UnscheduleDraft { id } => {
                self.workspace.draft(&id, Some(scope))?;
                Workspace::require_mutable_draft(self.state_directory, &id)?;
                self.workspace.unschedule_draft(&id, scope)?;

                Ok(json!({
                    "draft_id": id,
                    "status": "unscheduled",
                }))
            }

            Action::AbandonDraft { id } => {
                self.workspace.draft(&id, Some(scope))?;
                Workspace::require_mutable_draft(self.state_directory, &id)?;
                self.workspace.abandon_draft(&id, scope)?;

                Ok(json!({
                    "draft_id": id,
                    "status": "abandoned",
                }))
            }

            Action::SubmitDraft { id } => self.submit_draft(&id, scope, checkpoint),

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

    fn create_draft(
        &mut self,
        instructions: &str,
        scope: &BTreeSet<String>,
        checkpoint: &dyn Fn() -> io::Result<()>,
    ) -> io::Result<Value> {
        let instructions = EditorialInstructions::parse(instructions)?;
        let article = self.generate(instructions.as_str())?;
        checkpoint()?;
        let id = self.workspace.create_draft(article, scope)?;

        Ok(json!({
            "draft_id": id,
            "status": "created",
        }))
    }

    fn revise_draft(
        &mut self,
        id: &str,
        instructions: &str,
        scope: &BTreeSet<String>,
        checkpoint: &dyn Fn() -> io::Result<()>,
    ) -> io::Result<Value> {
        let draft = self.workspace.draft(id, Some(scope))?;
        Workspace::require_mutable_draft(self.state_directory, id)?;
        let instructions = EditorialInstructions::parse(instructions)?;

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

        checkpoint()?;
        self.workspace.revise_draft(id, article, scope)?;

        Ok(json!({
            "draft_id": id,
            "status": "revised",
        }))
    }

    fn schedule_draft(
        &mut self,
        id: &str,
        date: &str,
        scope: &BTreeSet<String>,
    ) -> io::Result<Value> {
        self.workspace.draft(id, Some(scope))?;
        Workspace::require_mutable_draft(self.state_directory, id)?;
        let date = CalendarDate::parse(date)?.into_string();

        self.workspace.schedule_draft(id, date.clone(), scope)?;

        Ok(json!({
            "draft_id": id,
            "scheduled_date": date,
        }))
    }

    fn submit_draft(
        &mut self,
        id: &str,
        scope: &BTreeSet<String>,
        checkpoint: &dyn Fn() -> io::Result<()>,
    ) -> io::Result<Value> {
        self.workspace.recover_submission(self.state_directory)?;
        let draft = self.workspace.draft(id, Some(scope))?;

        if let Some(url) = draft.submitted_pull_request() {
            return Ok(json!({
                "draft_id": id,
                "status": "submitted",
                "pull_request": url,
            }));
        }

        draft.require_submittable(&today_yyyy_mm_dd())?;

        let url = ContributionRun::open(
            self.target,
            self.personal_directory,
            self.state_directory,
            self.model,
        )?
        .run(draft.article(), checkpoint)?;

        // The mission is already durable: repair the corresponding local records
        // without requiring a second remote submission.
        self.workspace.recover_submission(self.state_directory)?;

        Ok(json!({
            "draft_id": id,
            "status": "submitted",
            "pull_request": url,
        }))
    }
}

impl Environment for EditorialEnvironment<'_> {
    fn context(&self, _: &AccessSnapshot, scope: &BTreeSet<String>) -> io::Result<Value> {
        if scope.contains("list_drafts") {
            self.workspace.inventory(scope)
        } else {
            Ok(json!({}))
        }
    }

    fn execute(
        &mut self,
        action: Value,
        _: &AccessSnapshot,
        scope: &BTreeSet<String>,
        checkpoint: &dyn Fn() -> io::Result<()>,
    ) -> io::Result<Value> {
        let action: Action = serde_json::from_value(action).map_err(io::Error::other)?;

        let result = self.perform(action, scope, checkpoint);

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
