use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{
    Directory, File, RelativePath,
};

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Assignment {
    organization: String,
    role: String,
    tools: Vec<String>,
}

impl Assignment {
    pub(crate) fn new(
        organization: String,
        role: String,
        tools: Vec<String>,
    ) -> io::Result<Self> {
        let assignment = Self {
            organization: organization.trim().to_string(),
            role: role.trim().to_string(),
            tools,
        };

        assignment.validate()?;

        Ok(assignment)
    }

    pub(crate) fn initialize(
        &self,
        directory: &Path,
    ) -> io::Result<()> {
        self.validate()?;

        let storage = Directory::open(directory)?;
        let path = RelativePath::new("assignment.json")?;

        if storage.entry_kind(&path)?.is_some() {
            let existing = Self::load(directory)?;

            if existing != *self {
                return Err(io::Error::other(
                    "A different assignment already exists for this collaborator",
                ));
            }

            return Ok(());
        }

        let content = serde_json::to_vec_pretty(self)
            .map_err(invalid_data)?;

        File::replace(&storage, &path, &content)
            .map_err(io::Error::from)
    }

    pub(crate) fn load(directory: &Path) -> io::Result<Self> {
        let directory = Directory::open(directory)?;
        let path = RelativePath::new("assignment.json")?;

        let content = File::read(&directory, &path)?;

        let assignment: Self = serde_json::from_slice(&content)
            .map_err(invalid_data)?;

        assignment.validate()?;

        Ok(assignment)
    }

    pub(crate) fn save(&self, directory: &Path) -> io::Result<()> {
        self.validate()?;

        let storage = Directory::open(directory)?;
        let path = RelativePath::new("assignment.json")?;
        let content = serde_json::to_vec_pretty(self)
            .map_err(invalid_data)?;

        File::replace(&storage, &path, &content)
            .map_err(io::Error::from)
    }

    pub(crate) fn grant_tool(&mut self, name: &str) -> io::Result<bool> {
        let name = name.trim();

        if name.is_empty() {
            return Err(invalid_data("Empty collaborator tool permission"));
        }

        if self.tools.iter().any(|tool| tool == name) {
            return Ok(false);
        }

        self.tools.push(name.to_string());
        self.validate()?;

        Ok(true)
    }

    pub(crate) fn revoke_tool(&mut self, name: &str) -> bool {
        let length = self.tools.len();
        self.tools.retain(|tool| tool != name);
        self.tools.len() != length
    }

    pub(crate) fn organization(&self) -> &str {
        &self.organization
    }

    pub(crate) fn role(&self) -> &str {
        &self.role
    }

    pub(crate) fn tools(&self) -> &[String] {
        &self.tools
    }

    fn validate(&self) -> io::Result<()> {
        if self.organization.trim().is_empty() {
            return Err(invalid_data(
                "Missing collaborator organization",
            ));
        }

        if self.role.trim().is_empty() {
            return Err(invalid_data(
                "Missing collaborator role",
            ));
        }

        if self.tools.iter().any(|tool| tool.trim().is_empty()) {
            return Err(invalid_data(
                "Empty collaborator tool permission",
            ));
        }

        let unique = self.tools.iter().collect::<std::collections::BTreeSet<_>>();

        if unique.len() != self.tools.len() {
            return Err(invalid_data(
                "Duplicate collaborator tool permission",
            ));
        }

        Ok(())
    }
}
