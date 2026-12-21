use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use bezotcorp_site_common::{
    invalid_data, today_yyyy_mm_dd,
};

use crate::collaborators::{
    Assignment, CalendarDate, DirectoryLock, EmploymentState, Experience,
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

        let (identity, persona) = self.initialize_identity(&assignment)?;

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

    fn initialize_identity(
        &self,
        assignment: &Assignment,
    ) -> io::Result<(Identity, Persona)> {
        let directory = Directory::open(self.directory)?;
        let path = RelativePath::new("recruitment.json")?;
        let identity = Identity::load(self.directory)?;
        let persona = Persona::load(self.directory)?;

        let recruitment = if directory.entry_kind(&path)?.is_some() {
            let content = File::read(&directory, &path)?;
            if content.len() > 2 * 1024 * 1024 {
                return Err(invalid_data("Recruitment journal exceeds storage limit"));
            }
            serde_json::from_slice::<Recruitment>(&content).map_err(invalid_data)?
        } else {
            match (&identity, &persona) {
                (Some(_), Some(_)) => {
                    Experience::Initialized {
                        date: today_yyyy_mm_dd(),
                        model: self.model.to_string(),
                    }
                    .record(self.directory)?;
                    return identity.zip(persona).ok_or_else(|| {
                        invalid_data("Incomplete collaborator identity state")
                    });
                }
                (None, None) => {
                    let (identity, persona) =
                        IdentityGenerator::new(self.model, assignment).generate()?;
                    let recruitment = Recruitment {
                        identity,
                        persona,
                        model: self.model.to_string(),
                        date: today_yyyy_mm_dd(),
                    };
                    let content = serde_json::to_vec_pretty(&recruitment)
                        .map_err(invalid_data)?;
                    File::replace(&directory, &path, &content)
                        .map_err(io::Error::from)?;
                    recruitment
                }
                _ => return Err(invalid_data("Incomplete collaborator identity without recruitment journal")),
            }
        };

        recruitment.identity.validate()?;
        recruitment.persona.validate()?;
        CalendarDate::parse(&recruitment.date)?;
        if recruitment.model.trim().is_empty() {
            return Err(invalid_data("Missing recruitment model"));
        }

        if let Some(existing) = &identity {
            if serde_json::to_value(existing).map_err(invalid_data)?
                != serde_json::to_value(&recruitment.identity).map_err(invalid_data)?
            {
                return Err(invalid_data("Recruitment journal conflicts with existing identity"));
            }
        }
        if let Some(existing) = &persona {
            if serde_json::to_value(existing).map_err(invalid_data)?
                != serde_json::to_value(&recruitment.persona).map_err(invalid_data)?
            {
                return Err(invalid_data("Recruitment journal conflicts with existing persona"));
            }
        }
        if identity.is_none() {
            recruitment.identity.save(self.directory)?;
        }
        if persona.is_none() {
            recruitment.persona.save(self.directory)?;
        }
        Experience::Initialized {
            date: recruitment.date,
            model: recruitment.model,
        }
        .record(self.directory)?;
        fs::remove_file(self.directory.join("recruitment.json"))?;

        Ok((recruitment.identity, recruitment.persona))
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Recruitment {
    identity: Identity,
    persona: Persona,
    model: String,
    date: String,
}
