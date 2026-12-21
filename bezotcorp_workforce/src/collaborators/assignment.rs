use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::RoleProfile;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Assignment {
    organization: String,
    role: String,
    profile: RoleProfile,
}

impl Assignment {
    pub(crate) fn new(
        organization: String,
        role: String,
        profile: RoleProfile,
    ) -> io::Result<Self> {
        let assignment = Self {
            organization: organization.trim().to_string(),
            role: role.trim().to_string(),
            profile,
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

            if !existing.same_as(self) {
                return Err(io::Error::other(
                    "A different assignment already exists for this collaborator",
                ));
            }

            return Ok(());
        }

        self.replace(directory)
    }

    pub(crate) fn replace(
        &self,
        directory: &Path,
    ) -> io::Result<()> {
        self.validate()?;

        let storage = Directory::open(directory)?;
        let path = RelativePath::new("assignment.json")?;

        let content =
            serde_json::to_vec_pretty(self).map_err(invalid_data)?;

        File::replace(&storage, &path, &content)
            .map_err(io::Error::from)
    }

    pub(crate) fn load(directory: &Path) -> io::Result<Self> {
        let directory = Directory::open(directory)?;
        let path = RelativePath::new("assignment.json")?;

        let content = File::read(&directory, &path)?;

        let assignment: Self =
            serde_json::from_slice(&content).map_err(invalid_data)?;

        assignment.validate()?;

        Ok(assignment)
    }

    pub(crate) fn organization(&self) -> &str {
        &self.organization
    }

    pub(crate) fn role(&self) -> &str {
        &self.role
    }

    pub(crate) fn profile(&self) -> RoleProfile {
        self.profile
    }

    pub(crate) fn same_as(&self, other: &Self) -> bool {
        self.organization == other.organization
            && self.role == other.role
            && self.profile == other.profile
    }

    pub(in crate::collaborators) fn validate(&self) -> io::Result<()> {
        if self.organization.trim().is_empty()
            || self.organization.len() > 256
        {
            return Err(invalid_data(
                "Invalid collaborator organization",
            ));
        }

        if self.role.trim().is_empty()
            || self.role.len() > 256
        {
            return Err(invalid_data("Invalid collaborator role"));
        }

        self.profile.permissions()?;

        Ok(())
    }
}
