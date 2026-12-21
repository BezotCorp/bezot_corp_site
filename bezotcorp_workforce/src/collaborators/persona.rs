use std::{io, path::Path};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

const MAXIMUM_ITEMS: usize = 32;
const MAXIMUM_ITEM_BYTES: usize = 512;
const MAXIMUM_TEXT_BYTES: usize = 4096;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Persona {
    personality: String,
    values: Vec<String>,
    interests: Vec<String>,
    preferences: Vec<String>,
    work_style: String,
    communication_style: String,
    biography_fr: String,
    biography_en: String,
}

impl Persona {
    pub(crate) fn new(
        personality: &str,
        values: Vec<String>,
        interests: Vec<String>,
        preferences: Vec<String>,
        work_style: &str,
        communication_style: &str,
        biography_fr: &str,
        biography_en: &str,
    ) -> io::Result<Self> {
        let persona = Self {
            personality: personality.trim().to_string(),
            values: Self::normalize(values),
            interests: Self::normalize(interests),
            preferences: Self::normalize(preferences),
            work_style: work_style.trim().to_string(),
            communication_style: communication_style.trim().to_string(),
            biography_fr: biography_fr.trim().to_string(),
            biography_en: biography_en.trim().to_string(),
        };

        persona.validate()?;

        Ok(persona)
    }

    pub(crate) fn load(directory: &Path) -> io::Result<Option<Self>> {
        let directory = Directory::open(directory)?;
        let path = RelativePath::new("persona.json")?;

        if directory.entry_kind(&path)?.is_none() {
            return Ok(None);
        }

        let content = File::read(&directory, &path)?;
        let persona: Self =
            serde_json::from_slice(&content).map_err(invalid_data)?;

        persona.validate()?;

        Ok(Some(persona))
    }

    pub(crate) fn save(&self, directory: &Path) -> io::Result<()> {
        self.validate()?;

        let directory = Directory::open(directory)?;
        let path = RelativePath::new("persona.json")?;

        let content =
            serde_json::to_vec_pretty(self).map_err(invalid_data)?;

        File::replace(&directory, &path, &content)
            .map_err(io::Error::from)
    }

    pub(crate) fn context(&self) -> io::Result<Value> {
        serde_json::to_value(self).map_err(invalid_data)
    }

    pub(crate) fn prompt(&self) -> io::Result<String> {
        serde_json::to_string(self).map_err(invalid_data)
    }

    fn normalize(values: Vec<String>) -> Vec<String> {
        values
            .into_iter()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .collect()
    }

    pub(in crate::collaborators) fn validate(&self) -> io::Result<()> {
        for value in [
            &self.personality,
            &self.work_style,
            &self.communication_style,
            &self.biography_fr,
            &self.biography_en,
        ] {
            if value.is_empty() || value.len() > MAXIMUM_TEXT_BYTES {
                return Err(invalid_data("Invalid persona text"));
            }
        }

        for values in [
            &self.values,
            &self.interests,
            &self.preferences,
        ] {
            if values.len() > MAXIMUM_ITEMS
                || values.iter().any(|value| {
                    value.is_empty()
                        || value.len() > MAXIMUM_ITEM_BYTES
                })
            {
                return Err(invalid_data("Invalid persona list"));
            }
        }

        Ok(())
    }
}
