use std::{io, path::PathBuf};

/// Resolves `input` against the current directory: the executable does not
/// know where it was built or installed from, only where it is run.
pub(crate) fn resolve_project_root(input: &str) -> io::Result<PathBuf> {
    let given = PathBuf::from(input);

    if bezotcorp_site_filesystem::PathOperations::exists(&given) {
        Ok(given)
    } else {
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("could not find project root '{input}' relative to the current directory"),
        ))
    }
}
