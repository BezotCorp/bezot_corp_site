use std::path::{Path, PathBuf};

use crate::Result;

pub struct PathOperations;

impl PathOperations {
    pub fn exists(path: impl AsRef<Path>) -> bool {
        path.as_ref().exists()
    }

    pub fn is_file(path: impl AsRef<Path>) -> bool {
        path.as_ref().is_file()
    }

    pub fn canonicalize(path: impl AsRef<Path>) -> Result<PathBuf> {
        Ok(path.as_ref().canonicalize()?)
    }
}
