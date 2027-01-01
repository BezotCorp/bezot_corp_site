use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
};

use serde_json::Value;

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::{DirectoryLock, ForgeIdentity};
use crate::invalid_input::invalid_input;

#[derive(Debug)]
pub(crate) struct ForgeRegistry {
    root: PathBuf,
}

impl ForgeRegistry {
    pub(crate) fn open(root: &Path) -> io::Result<Self> {
        Ok(Self {
            root: root.canonicalize()?,
        })
    }

    pub(crate) fn list(&self) -> io::Result<Value> {
        serde_json::to_value(self.load()?).map_err(invalid_data)
    }

    pub(crate) fn get(&self, name: &str) -> io::Result<ForgeIdentity> {
        Self::validate_name(name)?;

        let mut identities = self.load()?;

        identities.remove(name).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("Unknown forge identity: {name}"),
            )
        })
    }

    pub(crate) fn set(&self, name: &str, identity: ForgeIdentity) -> io::Result<()> {
        Self::validate_name(name)?;
        identity.validate()?;
        let lock = DirectoryLock::session(&self.root)?;
        let mut identities = self.load()?;
        identities.insert(name.to_string(), identity);
        let result = self.save(&identities);
        drop(lock);
        result
    }

    pub(crate) fn remove(&self, name: &str) -> io::Result<bool> {
        Self::validate_name(name)?;
        let lock = DirectoryLock::session(&self.root)?;
        let mut identities = self.load()?;
        let removed = identities.remove(name).is_some();

        if removed {
            self.save(&identities)?;
        }

        drop(lock);
        Ok(removed)
    }

    fn load(&self) -> io::Result<BTreeMap<String, ForgeIdentity>> {
        let directory = Directory::open(&self.root)?;
        let path = RelativePath::new("forges.json")?;

        if directory.entry_kind(&path)?.is_none() {
            return Ok(BTreeMap::new());
        }

        let content = File::read(&directory, &path)?;
        let identities: BTreeMap<String, ForgeIdentity> =
            serde_json::from_slice(&content).map_err(invalid_data)?;
        for (name, identity) in &identities {
            Self::validate_name(name)?;
            identity.validate()?;
        }
        Ok(identities)
    }

    fn save(&self, identities: &BTreeMap<String, ForgeIdentity>) -> io::Result<()> {
        let directory = Directory::open(&self.root)?;
        let path = RelativePath::new("forges.json")?;
        let content = serde_json::to_vec_pretty(identities).map_err(invalid_data)?;

        File::replace(&directory, &path, &content).map_err(io::Error::from)
    }

    fn validate_name(name: &str) -> io::Result<()> {
        if name.is_empty()
            || name.len() > 128
            || !name.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
            })
        {
            return Err(invalid_input("Invalid forge identity name"));
        }

        Ok(())
    }
}
