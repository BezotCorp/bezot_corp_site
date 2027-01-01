use std::{
    ffi::OsStr,
    path::{Component, Path, PathBuf},
};

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RelativePath(PathBuf);

impl RelativePath {
    pub fn new(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();

        if path.as_os_str().is_empty()
            || !path
                .components()
                .all(|component| matches!(component, Component::Normal(_)))
        {
            return Err(Error::InvalidPath(path.to_path_buf()));
        }

        Ok(Self(path.to_path_buf()))
    }

    pub fn join(&self, path: &RelativePath) -> Self {
        Self(self.0.join(&path.0))
    }

    pub fn file_name(&self) -> &OsStr {
        self.0.file_name().expect("validated relative path")
    }
}

impl AsRef<Path> for RelativePath {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}
