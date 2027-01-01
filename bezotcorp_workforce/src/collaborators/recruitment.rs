use std::fs;
use std::io;
use std::path::Path;

use bezotcorp_site_common::{invalid_data, today_yyyy_mm_dd};
use bezotcorp_site_filesystem::{Directory, File, RelativePath};
use serde::{Deserialize, Serialize};

use crate::collaborators::{
    CalendarDate, Experience, Identity, IdentityGenerator, Persona, ProfessionalContext,
};

const MAX_JOURNAL_BYTES: usize = 2 * 1024 * 1024;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Recruitment {
    identity: Identity,
    persona: Persona,
    model: String,
    date: String,
}

impl Recruitment {
    pub(crate) fn recover_or_generate(
        directory_path: &Path,
        model: &str,
        professional: &ProfessionalContext,
    ) -> io::Result<(Identity, Persona)> {
        let directory = Directory::open(directory_path)?;
        let path = RelativePath::new("recruitment.json")?;
        let identity = Identity::load(directory_path)?;
        let persona = Persona::load(directory_path)?;

        let recruitment = if directory.entry_kind(&path)?.is_some() {
            let content = File::read(&directory, &path)?;
            if content.len() > MAX_JOURNAL_BYTES {
                return Err(invalid_data("Recruitment journal exceeds storage limit"));
            }
            serde_json::from_slice::<Recruitment>(&content).map_err(invalid_data)?
        } else {
            match (&identity, &persona) {
                (Some(_), Some(_)) => {
                    Experience::Initialized {
                        date: today_yyyy_mm_dd(),
                        model: model.to_string(),
                    }
                    .record(directory_path)?;
                    return identity
                        .zip(persona)
                        .ok_or_else(|| invalid_data("Incomplete collaborator identity state"));
                }
                (None, None) => {
                    let (identity, persona) =
                        IdentityGenerator::new(model, professional).generate()?;
                    let recruitment = Recruitment {
                        identity,
                        persona,
                        model: model.to_string(),
                        date: today_yyyy_mm_dd(),
                    };
                    let content = serde_json::to_vec_pretty(&recruitment).map_err(invalid_data)?;
                    if content.len() > MAX_JOURNAL_BYTES {
                        return Err(invalid_data("Recruitment journal exceeds storage limit"));
                    }
                    File::replace(&directory, &path, &content).map_err(io::Error::from)?;
                    recruitment
                }
                _ => {
                    return Err(invalid_data(
                        "Incomplete collaborator identity without recruitment journal",
                    ));
                }
            }
        };

        recruitment.identity.validate()?;
        recruitment.persona.validate()?;
        CalendarDate::parse(&recruitment.date)?;
        if recruitment.model.trim().is_empty() {
            return Err(invalid_data("Missing recruitment model"));
        }

        if let Some(existing) = &identity
            && serde_json::to_value(existing).map_err(invalid_data)?
                != serde_json::to_value(&recruitment.identity).map_err(invalid_data)?
        {
            return Err(invalid_data(
                "Recruitment journal conflicts with existing identity",
            ));
        }
        if let Some(existing) = &persona
            && serde_json::to_value(existing).map_err(invalid_data)?
                != serde_json::to_value(&recruitment.persona).map_err(invalid_data)?
        {
            return Err(invalid_data(
                "Recruitment journal conflicts with existing persona",
            ));
        }
        if identity.is_none() {
            recruitment.identity.save(directory_path)?;
        }
        if persona.is_none() {
            recruitment.persona.save(directory_path)?;
        }
        Experience::Initialized {
            date: recruitment.date,
            model: recruitment.model,
        }
        .record(directory_path)?;
        fs::remove_file(directory_path.join("recruitment.json"))?;

        Ok((recruitment.identity, recruitment.persona))
    }
}
