use std::{io, path::Path, process::Command};

pub(crate) fn run_pnpm(working_directory: &Path, arguments: &[&str]) -> io::Result<()> {
    run_command(working_directory, "pnpm", arguments)
}

fn run_command(working_directory: &Path, program: &str, arguments: &[&str]) -> io::Result<()> {
    let status = Command::new(program)
        .args(arguments)
        .current_dir(working_directory)
        .status()?;

    if status.success() {
        Ok(())
    } else {
        let command = format!("{program} {}", arguments.join(" "));
        let message = match status.code() {
            Some(status) => format!("{command} exited with status {status}"),
            None => format!("{command} was terminated by a signal"),
        };
        Err(io::Error::other(message))
    }
}
