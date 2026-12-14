use std::{io, path::Path};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::RelativePath;

const PREBUILD: &str = "prebuild";

/// A path recorded in the assembler state, validated as a plain relative path
/// inside `prebuild/`.
pub(crate) struct PrebuildOutputPath {
    in_project: RelativePath,
    in_prebuild: RelativePath,
}

impl PrebuildOutputPath {
    pub(crate) fn new(path: &Path) -> io::Result<Self> {
        let inside = path.strip_prefix(PREBUILD).map_err(|_| {
            invalid_data(format!("output outside prebuild: {}", path.display()))
        })?;

        let in_prebuild = RelativePath::new(inside).map_err(|_| {
            invalid_data(format!("invalid prebuild output: {}", inside.display()))
        })?;

        Ok(Self {
            in_project: RelativePath::new(PREBUILD)?.join(&in_prebuild),
            in_prebuild,
        })
    }

    /// The path from the project root, `prebuild/` included.
    pub(crate) fn in_project(&self) -> &RelativePath {
        &self.in_project
    }

    /// The path from the prebuild directory.
    pub(crate) fn in_prebuild(&self) -> &RelativePath {
        &self.in_prebuild
    }
}
