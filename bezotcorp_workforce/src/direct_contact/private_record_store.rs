use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

use bezotcorp_site_common::invalid_data;
use serde::{Serialize, de::DeserializeOwned};

use crate::direct_contact::storage::Storage;

/// One durable document per identifier. Only the service holding the root
/// lifetime lock uses this store. Indexes are reconstructed from these files.
pub(crate) struct PrivateRecordStore {
    root: PathBuf,
    owner: u32,
    maximum: usize,
}

impl PrivateRecordStore {
    pub(crate) fn open(parent: &Path, name: &str, owner: u32, maximum: usize) -> io::Result<Self> {
        let root = parent.join(name);
        match DirBuilder::new().mode(0o700).create(&root) {
            Ok(()) => bezotcorp_site_filesystem::Directory::sync(parent)?,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
        Storage::require_directory(&root, owner)?;
        let metadata = root.symlink_metadata()?;
        if metadata.uid() != owner || metadata.mode() & 0o077 != 0 {
            return Err(invalid_data(
                "Private record directory must be service-owned and private",
            ));
        }
        Ok(Self {
            root,
            owner,
            maximum,
        })
    }

    fn valid_id(id: &str) -> bool {
        !id.is_empty()
            && id.len() <= 64
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    }

    fn path(&self, id: &str) -> io::Result<PathBuf> {
        if !Self::valid_id(id) {
            return Err(invalid_data("Invalid private record identifier"));
        }
        Ok(self.root.join(format!("{id}.json")))
    }

    /// Discard only an interrupted, unpublished temporary file while the
    /// exclusive service lock is held. Never discard a committed document.
    pub(crate) fn ids(&self) -> io::Result<Vec<String>> {
        let mut ids = Vec::new();
        let mut cleaned = false;
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            let name = entry
                .file_name()
                .into_string()
                .map_err(|_| invalid_data("Invalid private record filename"))?;
            if let Some(id) = name.strip_prefix(".pending-") {
                if !Self::valid_id(id) {
                    return Err(invalid_data("Invalid private temporary filename"));
                }
                Storage::require_file(&entry.path(), self.owner, true)?;
                fs::remove_file(entry.path())?;
                cleaned = true;
            } else if let Some(id) = name.strip_suffix(".json") {
                if !Self::valid_id(id) {
                    return Err(invalid_data("Invalid private record filename"));
                }
                Storage::require_file(&entry.path(), self.owner, true)?;
                ids.push(id.to_owned());
            } else {
                return Err(invalid_data("Unexpected private record directory entry"));
            }
        }
        if cleaned {
            bezotcorp_site_filesystem::Directory::sync(&self.root)?;
        }
        ids.sort_unstable();
        Ok(ids)
    }

    pub(crate) fn read<T: DeserializeOwned>(&self, id: &str) -> io::Result<Option<T>> {
        let path = self.path(id)?;
        match Storage::require_file(&path, self.owner, true) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        }
        let mut bytes = Vec::new();
        File::open(path)?
            .take(self.maximum as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > self.maximum {
            return Err(invalid_data("Private record exceeds size limit"));
        }
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(invalid_data)
    }

    /// Update the caller's index immediately after publication, even if the
    /// subsequent directory sync reports an uncertain durability outcome.
    pub(crate) fn write<T: Serialize>(
        &self,
        id: &str,
        record: &T,
        new: bool,
        published: impl FnOnce(),
    ) -> io::Result<()> {
        let path = self.path(id)?;
        match Storage::require_file(&path, self.owner, true) {
            Ok(()) if new => {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "Private record already exists",
                ));
            }
            Ok(()) => {}
            Err(error) if new && error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        let bytes = serde_json::to_vec(record).map_err(invalid_data)?;
        if bytes.len() > self.maximum {
            return Err(invalid_data("Private record exceeds size limit"));
        }

        let temporary = self.root.join(format!(".pending-{id}"));
        match Storage::require_file(&temporary, self.owner, true) {
            Ok(()) => fs::remove_file(&temporary)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        Storage::require_file(&temporary, self.owner, true)?;
        fs::rename(&temporary, &path)?;
        published();
        bezotcorp_site_filesystem::Directory::sync(&self.root).map_err(io::Error::from)
    }
}
