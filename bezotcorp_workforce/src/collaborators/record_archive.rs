use std::{
    fs, io,
    path::{Path, PathBuf},
};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};
use serde::{Serialize, de::DeserializeOwned};

const MAXIMUM_RECORD_BYTES: usize = 128 * 1024;

/// Immutable completed records. The caller copies a record here before
/// removing it from the active store and deduplicates reads by identifier.
pub(crate) struct RecordArchive {
    root: PathBuf,
}

impl RecordArchive {
    pub(crate) fn open(parent: &Path) -> io::Result<Self> {
        Self::open_named(parent, "archive")
    }

    pub(crate) fn open_named(parent: &Path, name: &str) -> io::Result<Self> {
        if !Self::valid_id(name) {
            return Err(invalid_data("Invalid archive name"));
        }
        let root = parent.join(name);
        fs::create_dir_all(&root)?;
        if !root.symlink_metadata()?.file_type().is_dir() {
            return Err(invalid_data("Invalid archive directory"));
        }
        Ok(Self { root })
    }

    pub(crate) fn valid_id(id: &str) -> bool {
        !id.is_empty()
            && id.len() <= 64
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    }

    pub(crate) fn ids(&self) -> io::Result<Vec<String>> {
        let mut ids = Vec::new();
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            let name = entry
                .file_name()
                .into_string()
                .map_err(|_| invalid_data("Invalid archive entry"))?;
            if let Some(id) = name.strip_suffix(".json") {
                if !Self::valid_id(id) || !entry.file_type()?.is_file() {
                    return Err(invalid_data("Invalid archived record identifier"));
                }
                ids.push(id.to_string());
            }
        }
        ids.sort_unstable();
        Ok(ids)
    }

    pub(crate) fn read<T: DeserializeOwned>(&self, id: &str) -> io::Result<Option<T>> {
        let storage = Directory::open(&self.root)?;
        let path = Self::path(id)?;
        if storage.entry_kind(&path)?.is_none() {
            return Ok(None);
        }
        let bytes = File::read_bounded(&storage, &path, MAXIMUM_RECORD_BYTES)?;
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(invalid_data)
    }

    pub(crate) fn write<T: Serialize>(&self, id: &str, record: &T) -> io::Result<()> {
        let storage = Directory::open(&self.root)?;
        let path = Self::path(id)?;
        let value = serde_json::to_value(record).map_err(invalid_data)?;

        if let Some(previous) = self.read::<serde_json::Value>(id)? {
            if previous != value {
                return Err(invalid_data("Archived record differs from active record"));
            }
            return self.sync_publication();
        }

        let bytes = serde_json::to_vec(&value).map_err(invalid_data)?;
        if bytes.len() > MAXIMUM_RECORD_BYTES {
            return Err(invalid_data("Archived record exceeds storage limit"));
        }
        File::replace(&storage, &path, &bytes)?;
        self.sync_publication()
    }

    /// On Unix persist both the archive entry and the archive directory
    /// before the caller removes an active record. A retry syncs again.
    fn sync_publication(&self) -> io::Result<()> {
        #[cfg(unix)]
        {
            bezotcorp_site_filesystem::Directory::sync(&self.root)?;
            let parent = self
                .root
                .parent()
                .ok_or_else(|| invalid_data("Missing archive parent"))?;
            bezotcorp_site_filesystem::Directory::sync(parent)?;
        }
        Ok(())
    }

    fn path(id: &str) -> io::Result<RelativePath> {
        if !Self::valid_id(id) {
            return Err(invalid_data("Invalid archived record identifier"));
        }
        RelativePath::new(format!("{id}.json")).map_err(io::Error::from)
    }
}
