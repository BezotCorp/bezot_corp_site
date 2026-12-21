use std::fs;
use std::io;
use std::path::Path;

use bezotcorp_site_common::{
    invalid_data, today_yyyy_mm_dd,
};

use crate::collaborators::{
    Assignment, DirectoryLock, EmploymentState, Experience,
    Identity, IdentityGenerator, Persona, RoleProfile, ToolState,
};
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

        assignment.initialize(self.directory)?;
        ToolState::initialize(self.directory)?;
        EmploymentState::initialize(self.directory)?;

        let identity = Identity::load(self.directory)?;
        let persona = Persona::load(self.directory)?;

        let (identity, persona) = match (identity, persona) {
            (Some(identity), Some(persona)) => {
                (identity, persona)
            }

            (None, None) => {
                let (identity, persona) =
                    IdentityGenerator::new(
                        self.model,
                        &assignment,
                    )
                    .generate()?;

                identity.save(self.directory)?;
                persona.save(self.directory)?;

                (identity, persona)
            }

            _ => {
                return Err(io::Error::other(
                    "Incomplete collaborator identity state",
                ));
            }
        };

        Experience::Initialized {
            date: today_yyyy_mm_dd(),
            model: self.model.to_string(),
        }
        .record(self.directory)?;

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
