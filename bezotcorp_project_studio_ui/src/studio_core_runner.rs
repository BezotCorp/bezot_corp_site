use std::{ffi::OsString, io, time::Duration};

use bezotcorp_site_communication::{ProcessCommand, ProcessOutput, block_on, locate_executable};

const STUDIO_CORE_ENV: &str = "BEZOTCORP_PROJECT_STUDIO_CORE";
const STUDIO_CORE_BINARY: &str = "bezotcorp_project_studio_core";

/// Saving a published entry pushes a branch and opens and merges a pull
/// request.
const CONTENT_COMMAND_DEADLINE: Duration = Duration::from_secs(15 * 60);

/// Preparing the site installs, builds, renders and checks it.
const PREPARE_SITE_DEADLINE: Duration = Duration::from_secs(60 * 60);

/// The largest answer is the JSON list of every content entry.
const MAXIMUM_OUTPUT_BYTES: usize = 64 * 1024 * 1024;

pub(crate) fn run_studio_core(args: &[OsString]) -> io::Result<ProcessOutput> {
    run_studio_core_with_stdin(args, b"")
}

pub(crate) fn run_studio_core_with_stdin(
    args: &[OsString],
    stdin_source: &[u8],
) -> io::Result<ProcessOutput> {
    capture(args, stdin_source, CONTENT_COMMAND_DEADLINE)
}

pub(crate) fn run_studio_core_to_prepare_site(args: &[OsString]) -> io::Result<ProcessOutput> {
    capture(args, b"", PREPARE_SITE_DEADLINE)
}

/// Builds (but does not run) a studio_core invocation for `content <args>`
/// against `project_root`, for callers that need to run it themselves —
/// e.g. the preview feature, which starts a long-lived server rather than
/// waiting for the process to exit.
pub(crate) fn studio_core_process(
    project_root: &std::path::Path,
    args: &[OsString],
) -> io::Result<ProcessCommand> {
    let mut full_args = vec![project_root.as_os_str().to_owned()];
    full_args.extend(args.iter().cloned());
    studio_core_command(&full_args)
}

fn capture(
    args: &[OsString],
    stdin_source: &[u8],
    deadline: Duration,
) -> io::Result<ProcessOutput> {
    let command = studio_core_command(args)?;

    Ok(block_on(command.capture(
        stdin_source,
        deadline,
        MAXIMUM_OUTPUT_BYTES,
    ))?)
}

fn studio_core_command(args: &[OsString]) -> io::Result<ProcessCommand> {
    Ok(
        ProcessCommand::new(locate_executable(STUDIO_CORE_ENV, STUDIO_CORE_BINARY)?)
            .args(args.iter().cloned()),
    )
}

pub(crate) fn studio_core_failure(output: &ProcessOutput) -> io::Error {
    let stderr = String::from_utf8_lossy(output.stderr()).trim().to_string();
    let stdout = String::from_utf8_lossy(output.stdout()).trim().to_string();
    let details = if stderr.is_empty() { stdout } else { stderr };

    io::Error::other(if details.is_empty() {
        "studio_core failed without output".to_string()
    } else {
        details
    })
}
