use std::{
    collections::BTreeSet,
    io,
    path::Path,
};

use serde_json::{json, Value};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{
    Directory, File, RelativePath,
};

use crate::collaborators::DirectoryLock;
use crate::graphs::{NodeId, Organization};

const MAX_ORGANIZATIONS: usize = 16384;
const MAX_STORAGE_BYTES: usize = 16 * 1024 * 1024;

pub(crate) struct OrganizationRegistry;

impl OrganizationRegistry {
    pub(crate) fn create(
        root: &Path,
        name: &str,
    ) -> io::Result<Value> {
        let _lock = DirectoryLock::session(root)?;

        let mut organizations = Self::load(root)?;

        let organization = Organization::new(name)?;

        let result = serde_json::to_value(&organization)
            .map_err(invalid_data)?;

        organizations.push(organization);

        Self::save(root, &organizations)?;

        Ok(result)
    }

    pub(crate) fn rename(
        root: &Path,
        id: &str,
        name: &str,
    ) -> io::Result<Value> {
        let id = NodeId::parse(id)?;

        let _lock = DirectoryLock::session(root)?;

        let mut organizations = Self::load(root)?;

        let organization = organizations
            .iter_mut()
            .find(|entry| entry.id() == id)
            .ok_or_else(Self::not_found)?;

        organization.rename(name)?;

        let result = serde_json::to_value(organization)
            .map_err(invalid_data)?;

        Self::save(root, &organizations)?;

        Ok(result)
    }

    pub(crate) fn read(
        root: &Path,
        id: &str,
    ) -> io::Result<Value> {
        let id = NodeId::parse(id)?;

        let organizations = Self::load(root)?;

        let organization = organizations
            .iter()
            .find(|entry| entry.id() == id)
            .ok_or_else(Self::not_found)?;

        serde_json::to_value(organization)
            .map_err(invalid_data)
    }

    pub(crate) fn list(root: &Path) -> io::Result<Value> {
        let organizations = Self::load(root)?;

        Ok(json!({
            "count": organizations.len(),
            "organizations": organizations,
        }))
    }

    fn not_found() -> io::Error {
        io::Error::new(
            io::ErrorKind::NotFound,
            "Unknown organization",
        )
    }

    fn load(root: &Path) -> io::Result<Vec<Organization>> {
        let directory = Directory::open(root)?;
        let path = RelativePath::new("organizations.json")?;

        if directory.entry_kind(&path)?.is_none() {
            return Ok(Vec::new());
        }

        let content = File::read(&directory, &path)?;

        if content.len() > MAX_STORAGE_BYTES {
            return Err(invalid_data(
                "Organization storage limit exceeded",
            ));
        }

        let organizations: Vec<Organization> =
            serde_json::from_slice(&content)
                .map_err(invalid_data)?;

        Self::validate(&organizations)?;

        Ok(organizations)
    }

    fn validate(
        organizations: &[Organization],
    ) -> io::Result<()> {
        if organizations.len() > MAX_ORGANIZATIONS {
            return Err(invalid_data(
                "Organization capacity exceeded",
            ));
        }

        let mut identifiers = BTreeSet::new();

        for organization in organizations {
            organization.validate()?;

            if !identifiers.insert(organization.id()) {
                return Err(invalid_data(
                    "Duplicate organization identifier",
                ));
            }
        }

        Ok(())
    }

    fn save(
        root: &Path,
        organizations: &[Organization],
    ) -> io::Result<()> {
        Self::validate(organizations)?;

        let content = serde_json::to_vec_pretty(organizations)
            .map_err(invalid_data)?;

        if content.len() > MAX_STORAGE_BYTES {
            return Err(invalid_data(
                "Organization storage limit exceeded",
            ));
        }

        let directory = Directory::open(root)?;
        let path = RelativePath::new("organizations.json")?;

        File::replace(&directory, &path, &content)
            .map_err(io::Error::from)
    }
}
