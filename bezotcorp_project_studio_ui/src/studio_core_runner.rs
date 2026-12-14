use std::{
    ffi::OsString,
    io::{self, Write},
    path::Path,
    process::{Command, Output, Stdio},
};

use bezotcorp_site_common::locate_executable;

const STUDIO_CORE_ENV: &str = "BEZOTCORP_PROJECT_STUDIO_CORE";
const STUDIO_CORE_BINARY: &str = "bezotcorp_project_studio_core";

pub(crate) fn run_studio_core(args: &[OsString]) -> io::Result<Output> {
    studio_core_command(args).output()
}

pub(crate) fn run_studio_core_with_stdin(
    args: &[OsString],
    stdin_source: &[u8],
) -> io::Result<Output> {
    let mut child = studio_core_command(args)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("could not open studio_core stdin"))?;
    stdin.write_all(stdin_source)?;
    drop(stdin);

    child.wait_with_output()
}

/// Builds (but does not run) a studio_core invocation for `content <args>`
/// against `project_root`, for callers that need to spawn it themselves —
/// e.g. the preview feature, which starts a long-lived server rather than
/// waiting for the process to exit.
pub(crate) fn studio_core_process(project_root: &Path, args: &[OsString]) -> Command {
    let mut full_args = vec![project_root.as_os_str().to_owned()];
    full_args.extend(args.iter().cloned());
    studio_core_command(&full_args)
}

fn studio_core_command(args: &[OsString]) -> Command {
    let mut command = Command::new(locate_executable(STUDIO_CORE_ENV, STUDIO_CORE_BINARY));
    command.args(args);
    command
}

pub(crate) fn studio_core_failure(output: &Output) -> io::Error {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let details = if stderr.is_empty() { stdout } else { stderr };

    io::Error::other(if details.is_empty() {
        "studio_core failed without output".to_string()
    } else {
        details
    })
}
