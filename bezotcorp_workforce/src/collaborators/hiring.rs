use std::fs;
use std::io;
use std::path::Path;

use bezotcorp_site_common::{invalid_data, today_yyyy_mm_dd};

use crate::collaborators::{
    Assignment, DirectoryLock, Experience, Identity, IdentityGenerator, ToolState,
};
use crate::invalid_input::invalid_input;
use crate::tools::Profile;

pub(crate) struct Hiring<'a> {
    directory: &'a Path,
    model: &'a str,
    organization: &'a str,
    role: &'a str,
    profile: Profile,
}

impl<'a> Hiring<'a> {
    pub(crate) fn new(
        directory: &'a Path,
        model: &'a str,
        organization: &'a str,
        role: &'a str,
        profile: Profile,
    ) -> Self {
        Self {
            directory,
            model,
            organization,
            role,
            profile,
        }
    }

    pub(crate) fn editor_in_chief(directory: &'a Path, model: &'a str) -> Self {
        Self::new(
            directory,
            model,
            "BezotCorp",
            "Rédactrice en chef",
            Profile::Editorial,
        )
    }

    pub(crate) fn run(&self) -> io::Result<()> {
        if self.model.trim().is_empty() {
            return Err(invalid_input("Missing inference model"));
        }

        let permissions = self.profile.permissions()?;

        let assignment = Assignment::new(self.organization.to_string(), self.role.to_string())?;

        fs::create_dir_all(self.directory)?;

        let _state_lock = DirectoryLock::session(self.directory)?;

        assignment.initialize(self.directory)?;

        ToolState::initialize(self.directory, &assignment, &permissions)?;

        let identity = match Identity::load(self.directory)? {
            Some(identity) => identity,

            None => {
                let identity = IdentityGenerator::new(self.model, &assignment).generate()?;

                identity.save(self.directory)?;

                identity
            }
        };

        Experience::Initialized {
            date: today_yyyy_mm_dd(),
            model: self.model.to_string(),
        }
        .record(self.directory)?;

        println!(
            "{}",
            serde_json::to_string_pretty(&identity).map_err(invalid_data)?,
        );

        Ok(())
    }
}
