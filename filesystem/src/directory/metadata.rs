use std::io::ErrorKind;

use crate::{Directory, Error, RelativePath, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Directory,
    SymbolicLink,
    Other,
}

impl Directory {
    /// Inspects an entry without following its final symbolic link.
    pub fn entry_kind(
        &self,
        path: &RelativePath,
    ) -> Result<Option<EntryKind>> {
        let metadata = match self.handle().symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Ok(None);
            }
            Err(error) => return Err(error.into()),
        };

        let kind = metadata.file_type();

        Ok(Some(if kind.is_symlink() {
            EntryKind::SymbolicLink
        } else if kind.is_file() {
            EntryKind::File
        } else if kind.is_dir() {
            EntryKind::Directory
        } else {
            EntryKind::Other
        }))
    }

    /// Rejects existing symbolic links along a relative path.
    ///
    /// This is a validation operation, not a filesystem transaction.
    pub fn reject_symbolic_links(
        &self,
        path: &RelativePath,
    ) -> Result<()> {
        let mut prefix = std::path::PathBuf::new();

        for component in path.as_ref().components() {
            prefix.push(component.as_os_str());
            let relative = RelativePath::new(&prefix)?;

            match self.entry_kind(&relative)? {
                Some(EntryKind::SymbolicLink) => {
                    return Err(Error::UnsupportedEntry(prefix));
                }
                None => break,
                _ => {}
            }
        }

        Ok(())
    }
}
