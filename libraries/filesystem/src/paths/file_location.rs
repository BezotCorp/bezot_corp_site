use std::path::Path;

use crate::{Directory, Error, RelativePath, Result};

/// Resolves a trusted file location into its parent directory
/// capability and its relative filename.
pub fn open_file_location(
    path: impl AsRef<Path>,
) -> Result<(Directory, RelativePath)> {
    let path = path.as_ref();

    let name = path.file_name().ok_or_else(|| {
        Error::InvalidPath(path.to_path_buf())
    })?;

    let parent = path.parent().ok_or_else(|| {
        Error::InvalidPath(path.to_path_buf())
    })?;

    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };

    Ok((
        Directory::open(parent)?,
        RelativePath::new(name)?,
    ))
}
