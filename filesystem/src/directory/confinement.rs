use std::path::Path;

use cap_std::{ambient_authority, fs::Dir};

use crate::{RelativePath, Result};

#[derive(Debug)]
pub struct Directory {
    handle: Dir,
}

impl Directory {
    /// Opens an explicitly trusted filesystem root.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Ok(Self {
            handle: Dir::open_ambient_dir(path, ambient_authority())?,
        })
    }

    pub fn open_directory(&self, path: &RelativePath) -> Result<Self> {
        Ok(Self {
            handle: self.handle.open_dir(path)?,
        })
    }

    pub fn create_directories(&self, path: &RelativePath) -> Result<()> {
        self.handle.create_dir_all(path)?;
        Ok(())
    }

    pub(crate) fn handle(&self) -> &Dir {
        &self.handle
    }
}
