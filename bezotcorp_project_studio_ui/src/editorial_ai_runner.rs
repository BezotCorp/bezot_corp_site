use std::ffi::OsString;
use std::io;
use std::process::{Command, Output};

use bezotcorp_site_common::locate_executable;

const EDITORIAL_AI_ENV: &str = "BEZOTCORP_PROJECT_EDITORIAL_AI";
const EDITORIAL_AI_BINARY: &str = "bezotcorp_project_editorial_ai";

pub(crate) fn run_editorial_ai(args: &[OsString]) -> io::Result<Output> {
    editorial_ai_command(args).output()
}

fn editorial_ai_command(args: &[OsString]) -> Command {
    let mut command = Command::new(locate_executable(EDITORIAL_AI_ENV, EDITORIAL_AI_BINARY));
    command.args(args);
    command
}

pub(crate) fn editorial_ai_failure(output: &Output) -> io::Error {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let details = if stderr.is_empty() { stdout } else { stderr };

    io::Error::other(if details.is_empty() {
        "bezotcorp_project_editorial_ai failed without output".to_string()
    } else {
        details
    })
}
