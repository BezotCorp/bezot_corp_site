use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
};

/// Finds the executable of another component of the suite, without knowing
/// where the suite was built or installed.
///
/// Order: the file named by `environment_variable`, then the executable next
/// to the running one (a suite installed in one directory), then the bare
/// `binary_name`, which the operating system looks up in `PATH`.
pub fn locate_executable(environment_variable: &str, binary_name: &str) -> PathBuf {
    explicit_executable(environment_variable)
        .or_else(|| sibling_executable(binary_name))
        .unwrap_or_else(|| PathBuf::from(binary_name))
}

fn explicit_executable(environment_variable: &str) -> Option<PathBuf> {
    env::var_os(environment_variable)
        .map(OsString::from)
        .map(PathBuf::from)
        .filter(|path| path.is_file())
}

fn sibling_executable(binary_name: &str) -> Option<PathBuf> {
    env::current_exe()
        .ok()
        .as_deref()
        .and_then(Path::parent)
        .map(|directory| {
            let mut name = OsString::from(binary_name);
            name.push(env::consts::EXE_SUFFIX);
            directory.join(name)
        })
        .filter(|path| path.is_file())
}
