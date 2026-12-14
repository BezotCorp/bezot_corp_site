use cap_std::fs::FileType;

use crate::{Error, RelativePath, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Directory,
    SymbolicLink,
    Other,
}

impl EntryKind {
    /// Rejects an entry if it is a symbolic link.
    pub(crate) fn reject_symbolic_link(self, path: &RelativePath) -> Result<()> {
        match self {
            Self::SymbolicLink => Err(Error::UnsupportedEntry(path.as_ref().to_path_buf())),
            _ => Ok(()),
        }
    }
}

impl From<FileType> for EntryKind {
    fn from(kind: FileType) -> Self {
        if kind.is_symlink() {
            Self::SymbolicLink
        } else if kind.is_file() {
            Self::File
        } else if kind.is_dir() {
            Self::Directory
        } else {
            Self::Other
        }
    }
}
