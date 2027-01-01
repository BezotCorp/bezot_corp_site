use std::{
    io,
    path::{Path, PathBuf},
};

use bezotcorp_site_communication::{ProcessCommand, locate_executable};

const STUDIO_CORE_ENV: &str = "BEZOTCORP_PROJECT_STUDIO_CORE";
const STUDIO_CORE_BINARY: &str = "bezotcorp_project_studio_core";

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

/// A `bezotcorp_project_studio_core` invocation on `project_root`.
pub(crate) fn studio_core_command<const N: usize>(
    project_root: &Path,
    args: [&str; N],
) -> io::Result<ProcessCommand> {
    Ok(
        ProcessCommand::new(locate_executable(STUDIO_CORE_ENV, STUDIO_CORE_BINARY)?)
            .arg(project_root)
            .args(args),
    )
}
