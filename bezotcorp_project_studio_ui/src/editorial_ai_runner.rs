use std::{ffi::OsString, io, time::Duration};

use bezotcorp_site_communication::{ProcessCommand, ProcessOutput, block_on, locate_executable};

const EDITORIAL_AI_ENV: &str = "BEZOTCORP_PROJECT_EDITORIAL_AI";
const EDITORIAL_AI_BINARY: &str = "bezotcorp_project_editorial_ai";

/// A local model may need to be loaded, then drafts or reviews several
/// articles one after the other.
const EDITORIAL_AI_DEADLINE: Duration = Duration::from_secs(30 * 60);
const MAXIMUM_OUTPUT_BYTES: usize = 64 * 1024 * 1024;

pub(crate) fn run_editorial_ai(args: &[OsString]) -> io::Result<ProcessOutput> {
    let command = ProcessCommand::new(locate_executable(EDITORIAL_AI_ENV, EDITORIAL_AI_BINARY)?)
        .args(args.iter().cloned());

    Ok(block_on(command.capture(
        b"",
        EDITORIAL_AI_DEADLINE,
        MAXIMUM_OUTPUT_BYTES,
    ))?)
}

pub(crate) fn editorial_ai_failure(output: &ProcessOutput) -> io::Error {
    let stderr = String::from_utf8_lossy(output.stderr()).trim().to_string();
    let stdout = String::from_utf8_lossy(output.stdout()).trim().to_string();
    let details = if stderr.is_empty() { stdout } else { stderr };

    io::Error::other(if details.is_empty() {
        "bezotcorp_project_editorial_ai failed without output".to_string()
    } else {
        details
    })
}
