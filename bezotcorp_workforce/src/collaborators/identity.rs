use std::{io, path::Path};

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::{invalid_data, today_yyyy_mm_dd};
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::CalendarDate;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Identity {
    first_name: String,
    last_name: String,
    birth_date: String,
    avatar_svg: String,
}

impl Identity {
    pub(crate) fn new(
        first_name: &str,
        last_name: &str,
        birth_date: &str,
        avatar_svg: &str,
    ) -> io::Result<Self> {
        let identity = Self {
            first_name: first_name.trim().to_string(),
            last_name: last_name.trim().to_string(),
            birth_date: birth_date.trim().to_string(),
            avatar_svg: avatar_svg.trim().to_string(),
        };

        identity.validate()?;

        Ok(identity)
    }

    pub(crate) fn load(directory: &Path) -> io::Result<Option<Self>> {
        let directory = Directory::open(directory)?;
        let path = RelativePath::new("identity.json")?;

        if directory.entry_kind(&path)?.is_none() {
            return Ok(None);
        }

        let content = File::read(&directory, &path)?;
        let identity: Self =
            serde_json::from_slice(&content).map_err(invalid_data)?;

        identity.validate()?;

        Ok(Some(identity))
    }

    pub(crate) fn save(&self, directory: &Path) -> io::Result<()> {
        self.validate()?;

        let directory = Directory::open(directory)?;
        let path = RelativePath::new("identity.json")?;

        let content =
            serde_json::to_vec_pretty(self).map_err(invalid_data)?;

        File::replace(&directory, &path, &content)
            .map_err(io::Error::from)
    }

    pub(crate) fn full_name(&self) -> String {
        format!("{} {}", self.first_name, self.last_name)
    }

    pub(in crate::collaborators) fn validate(&self) -> io::Result<()> {
        if self.first_name.is_empty()
            || self.first_name.len() > 160
            || self.last_name.is_empty()
            || self.last_name.len() > 160
        {
            return Err(invalid_data("Invalid collaborator name"));
        }

        CalendarDate::parse(&self.birth_date)?;

        if self.birth_date > today_yyyy_mm_dd() {
            return Err(invalid_data(
                "Collaborator birth date cannot be in the future",
            ));
        }

        if self.avatar_svg.is_empty()
            || self.avatar_svg.len() > 128 * 1024
        {
            return Err(invalid_data("Invalid collaborator avatar"));
        }

        Ok(())
    }
}
