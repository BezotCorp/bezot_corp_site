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
    pub(crate) fn from_generated(value: &Value) -> io::Result<Self> {
        let text = |name: &str| -> io::Result<String> {
            value
                .get(name)
                .and_then(Value::as_str)
                .map(|text| text.trim().to_owned())
                .ok_or_else(|| invalid_data(format!("Missing generated identity field: {name}")))
        };

        let list = |name: &str| -> io::Result<Vec<String>> {
            let entries = value
                .get(name)
                .and_then(Value::as_array)
                .ok_or_else(|| invalid_data(format!("Missing generated persona field: {name}")))?;

            let values = entries
                .iter()
                .map(|entry| {
                    entry.as_str().map(str::to_owned).ok_or_else(|| {
                        invalid_data(format!("Invalid generated persona field: {name}"))
                    })
                })
                .collect::<io::Result<Vec<_>>>()?;

            Ok(Self::normalize(values))
        };

        let persona = Self {
            personality: text("personality")?,
            values: list("values")?,
            interests: list("interests")?,
            preferences: list("preferences")?,
            work_style: text("work_style")?,
            communication_style: text("communication_style")?,
            biography_fr: text("biography_fr")?,
            biography_en: text("biography_en")?,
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
        let persona: Self = serde_json::from_slice(&content).map_err(invalid_data)?;

        persona.validate()?;

        Ok(Some(persona))
    }

    pub(crate) fn save(&self, directory: &Path) -> io::Result<()> {
        self.validate()?;

        let directory = Directory::open(directory)?;
        let path = RelativePath::new("persona.json")?;

        let content = serde_json::to_vec_pretty(self).map_err(invalid_data)?;

        File::replace(&directory, &path, &content).map_err(io::Error::from)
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

    pub(crate) fn validate(&self) -> io::Result<()> {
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

        for values in [&self.values, &self.interests, &self.preferences] {
            if values.len() > MAXIMUM_ITEMS
                || values
                    .iter()
                    .any(|value| value.is_empty() || value.len() > MAXIMUM_ITEM_BYTES)
            {
                return Err(invalid_data("Invalid persona list"));
            }
        }

        Ok(())
    }
}
