use std::fs;
use std::io;
use std::path::Path;

use bezotcorp_site_common::invalid_data;

use crate::collaborators::{
    Assignment, DirectoryLock, EmploymentState, RoleProfile, ToolState,
};
use crate::collaborators::recruitment::Recruitment;
use crate::collaborators::assignment_transition::AssignmentTransition;
use crate::invalid_input::invalid_input;

pub(crate) struct Hiring<'a> {
    directory: &'a Path,
    model: &'a str,
    organization: &'a str,
    role: &'a str,
    profile: RoleProfile,
}

impl<'a> Hiring<'a> {
    pub(crate) fn new(
        directory: &'a Path,
        model: &'a str,
        organization: &'a str,
        role: &'a str,
        profile: RoleProfile,
    ) -> Self {
        Self {
            directory,
            model,
            organization,
            role,
            profile,
        }
    }

    pub(crate) fn editor_in_chief(
        directory: &'a Path,
        model: &'a str,
    ) -> Self {
        Self::new(
            directory,
            model,
            "BezotCorp",
            "Rédactrice en chef",
            RoleProfile::Editorial,
        )
    }

    pub(crate) fn run(&self) -> io::Result<()> {
        if self.model.trim().is_empty() {
            return Err(invalid_input(
                "Missing inference model",
            ));
        }

        let assignment = Assignment::new(
            self.organization.to_string(),
            self.role.to_string(),
            self.profile,
        )?;

        fs::create_dir_all(self.directory)?;

        let _state_lock =
            DirectoryLock::session(self.directory)?;

        let _tool_lock =
            DirectoryLock::tool_administration(self.directory)?;

        AssignmentTransition::recover(self.directory)?;

        assignment.initialize(self.directory)?;
        ToolState::initialize(self.directory)?;
        EmploymentState::initialize(self.directory)?;

        drop(_tool_lock);

        let (identity, persona) = Recruitment::recover_or_generate(self.directory, self.model, &assignment)?;

        let output = serde_json::json!({
            "identity": identity,
            "persona": persona,
            "assignment": {
                "organization": assignment.organization(),
                "role": assignment.role(),
                "profile": assignment.profile().as_str(),
                "responsibilities": assignment
                    .profile()
                    .responsibilities(),
            },
        });

        println!(
            "{}",
            serde_json::to_string_pretty(&output)
                .map_err(invalid_data)?,
        );

        Ok(())
    }

}
