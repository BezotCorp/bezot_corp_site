use std::{
    io,
    path::{Path, PathBuf},
    time::Duration,
};

use bezotcorp_site_communication::{Error, ProcessCommand, block_on, locate_executable};

const PNPM_ENVIRONMENT_VARIABLE: &str = "BEZOTCORP_PNPM";
const PNPM_BINARY: &str = "pnpm";

/// Installing, linting, type-checking and building the site each finish well
/// within this; a command still running after it is stuck.
const BUILD_STEP_DEADLINE: Duration = Duration::from_secs(30 * 60);

/// Runs `pnpm` with inherited terminal streams and a deadline.
pub(crate) fn run_pnpm(working_directory: &Path, arguments: &[&str]) -> io::Result<()> {
    let command = pnpm_command(working_directory, arguments)?;

    block_on(command.run(BUILD_STEP_DEADLINE))
        .map_err(|error| failure(&command_line(arguments), error))
}

/// Runs `pnpm` for as long as it serves, which has no deadline: the preview
/// server runs until it is stopped.
pub(crate) fn serve_pnpm(working_directory: &Path, arguments: &[&str]) -> io::Result<()> {
    let command = pnpm_command(working_directory, arguments)?;

    block_on(command.run_until_exit()).map_err(|error| failure(&command_line(arguments), error))
}

pub(crate) fn node_executable() -> io::Result<PathBuf> {
    Ok(locate_executable("BEZOTCORP_NODE", "node")?)
}

fn pnpm_command(working_directory: &Path, arguments: &[&str]) -> io::Result<ProcessCommand> {
    let program = locate_executable(PNPM_ENVIRONMENT_VARIABLE, PNPM_BINARY)?;

    Ok(ProcessCommand::new(program)
        .args(arguments)
        .current_dir(working_directory))
}

fn command_line(arguments: &[&str]) -> String {
    format!("{PNPM_BINARY} {}", arguments.join(" "))
}

fn failure(command: &str, error: Error) -> io::Error {
    match error {
        Error::ProcessFailed(status) => io::Error::other(match status.code() {
            Some(code) => format!("{command} exited with status {code}"),
            None => format!("{command} was terminated by a signal"),
        }),
        Error::Timeout => io::Error::new(
            io::ErrorKind::TimedOut,
            format!("{command} did not finish within {BUILD_STEP_DEADLINE:?}"),
        ),
        error => {
            let error = io::Error::from(error);

            io::Error::new(error.kind(), format!("could not run {command}: {error}"))
        }
    }
}
