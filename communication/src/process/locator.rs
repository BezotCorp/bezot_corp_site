use std::{
    env,
    ffi::{OsStr, OsString},
    path::PathBuf,
};

use crate::{Error, Result};

/// Resolves an executable from an explicit override, a sibling
/// executable or the system executable search path.
///
/// An invalid explicit override is an error, not a silent fallback.
pub fn locate_executable(
    environment_variable: &str,
    binary_name: &str,
) -> Result<PathBuf> {
    if let Some(explicit) = env::var_os(environment_variable) {
        return resolve(explicit);
    }

    if let Ok(current) = env::current_exe()
        && let Some(parent) = current.parent()
    {
        let mut name = OsString::from(binary_name);
        name.push(env::consts::EXE_SUFFIX);

        let candidate = parent.join(name);

        if let Ok(path) = which::which(candidate) {
            return Ok(path);
        }
    }

    resolve(binary_name)
}

fn resolve(program: impl AsRef<OsStr>) -> Result<PathBuf> {
    let program = program.as_ref();

    which::which(program).map_err(|_| {
        Error::ExecutableNotFound(program.to_string_lossy().into_owned())
    })
}
