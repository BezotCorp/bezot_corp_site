use std::{io, path::Path};

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Identity {
    first_name: String,
    last_name: String,
    symbolic_age: u32,
    persona: String,
    biography_fr: String,
    biography_en: String,
    avatar_svg: String,
}

impl Identity {
    pub(crate) fn load(directory: &Path) -> io::Result<Option<Self>> {
        let directory = Directory::open(directory)?;
        let path = RelativePath::new("identity.json")?;

        if directory.entry_kind(&path)?.is_none() {
            return Ok(None);
        }

        let content = File::read(&directory, &path)?;
        let identity: Self = serde_json::from_slice(&content).map_err(invalid_data)?;

        identity.validate()?;

        Ok(Some(identity))
    }

    pub(crate) fn save(&self, directory: &Path) -> io::Result<()> {
        self.validate()?;

        let directory = Directory::open(directory)?;
        let path = RelativePath::new("identity.json")?;
        let content = serde_json::to_vec_pretty(self).map_err(invalid_data)?;

        File::replace(&directory, &path, &content).map_err(io::Error::from)
    }

    pub(crate) fn full_name(&self) -> String {
        format!("{} {}", self.first_name, self.last_name)
    }

    pub(crate) fn persona(&self) -> &str {
        &self.persona
    }

    pub(crate) fn validate(&self) -> io::Result<()> {
        let fields = [
            ("first_name", &self.first_name),
            ("last_name", &self.last_name),
            ("persona", &self.persona),
            ("biography_fr", &self.biography_fr),
            ("biography_en", &self.biography_en),
            ("avatar_svg", &self.avatar_svg),
        ];

        for (name, value) in fields {
            if value.trim().is_empty() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Identity field {name} is empty"),
                ));
            }
        }

        if self.symbolic_age == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Symbolic age must be positive",
            ));
        }

        if self.avatar_svg.len() > 128 * 1024 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Avatar exceeds the permitted size",
            ));
        }

        Ok(())
    }
}
