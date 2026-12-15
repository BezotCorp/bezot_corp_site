use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Assignment {
    organization: String,
    role: String,

    #[serde(default, rename = "tools", skip_serializing)]
    legacy_tools: Vec<String>,
}

impl Assignment {
    pub(crate) fn new(organization: String, role: String) -> io::Result<Self> {
        let assignment = Self {
            organization: organization.trim().to_string(),
            role: role.trim().to_string(),
            legacy_tools: Vec::new(),
        };

        assignment.validate()?;

        Ok(assignment)
    }

    pub(crate) fn initialize(&self, directory: &Path) -> io::Result<()> {
        self.validate()?;

        let storage = Directory::open(directory)?;
        let path = RelativePath::new("assignment.json")?;

        if storage.entry_kind(&path)?.is_some() {
            let existing = Self::load(directory)?;

            if existing.organization != self.organization || existing.role != self.role {
                return Err(io::Error::other(
                    "A different assignment already exists for this collaborator",
                ));
            }

            return Ok(());
        }

        let content = serde_json::to_vec_pretty(self).map_err(invalid_data)?;

        File::replace(&storage, &path, &content).map_err(io::Error::from)
    }

    pub(crate) fn load(directory: &Path) -> io::Result<Self> {
        let directory = Directory::open(directory)?;
        let path = RelativePath::new("assignment.json")?;

        let content = File::read(&directory, &path)?;

        let assignment: Self = serde_json::from_slice(&content).map_err(invalid_data)?;

        assignment.validate()?;

        Ok(assignment)
    }

    pub(crate) fn organization(&self) -> &str {
        &self.organization
    }

    pub(crate) fn role(&self) -> &str {
        &self.role
    }

    pub(crate) fn legacy_tools(&self) -> &[String] {
        &self.legacy_tools
    }

    fn validate(&self) -> io::Result<()> {
        if self.organization.trim().is_empty() {
            return Err(invalid_data("Missing collaborator organization"));
        }

        if self.role.trim().is_empty() {
            return Err(invalid_data("Missing collaborator role"));
        }

        if self.legacy_tools.iter().any(|tool| tool.trim().is_empty()) {
            return Err(invalid_data("Empty legacy collaborator tool permission"));
        }

        Ok(())
    }
}
