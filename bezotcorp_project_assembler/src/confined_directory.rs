use std::{io, path::Path};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, Error, RelativePath, open_file_location};

/// Rejects every symbolic link along `path`, `what` names the output
/// being checked in the error.
///
/// This is a validation, not a guarantee against a concurrent change.
pub(crate) fn reject_symbolic_links(
    root: &Directory,
    path: &RelativePath,
    what: &str,
) -> io::Result<()> {
    root.reject_symbolic_links(path)
        .map_err(|error| match error {
            Error::UnsupportedEntry(link) => {
                invalid_data(format!("symbolic link in {what}: {}", link.display()))
            }
            error => error.into(),
        })
}

/// Opens the directory at `path`, refusing a directory that is itself a
/// symbolic link.
pub(crate) fn open_directory_rejecting_links(path: &Path, what: &str) -> io::Result<Directory> {
    let (parent, name) = open_file_location(path)?;

    reject_symbolic_links(&parent, &name, what)?;

    Ok(parent.open_directory(&name)?)
}
