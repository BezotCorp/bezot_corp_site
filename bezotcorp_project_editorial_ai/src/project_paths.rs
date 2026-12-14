use std::{io, path::PathBuf};

use bezotcorp_site_common::locate_executable;

const STUDIO_CORE_ENV: &str = "BEZOTCORP_PROJECT_STUDIO_CORE";
const STUDIO_CORE_BINARY: &str = "bezotcorp_project_studio_core";

/// Resolves `input` against the current directory: the executable does not
/// know where it was built or installed from, only where it is run.
pub(crate) fn resolve_project_root(input: &str) -> io::Result<PathBuf> {
    let given = PathBuf::from(input);

    if given.exists() {
        Ok(given)
    } else {
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("could not find project root '{input}' relative to the current directory"),
        ))
    }
}

pub(crate) fn studio_core_executable() -> PathBuf {
    locate_executable(STUDIO_CORE_ENV, STUDIO_CORE_BINARY)
}
