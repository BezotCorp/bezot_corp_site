use std::{ffi::OsString, io, path::Path, process::Command};

pub(crate) fn run_command(program: &Path, args: Vec<String>) -> io::Result<()> {
    let command = format!("{} {}", program.display(), args.join(" "));
    let status = Command::new(program)
        .args(args.iter().map(OsString::from))
        .status()
        .map_err(|error| {
            io::Error::new(error.kind(), format!("could not start {command}: {error}"))
        })?;

    if status.success() {
        Ok(())
    } else {
        let message = match status.code() {
            Some(status) => format!("{command} exited with status {status}"),
            None => format!("{command} was terminated by a signal"),
        };
        Err(io::Error::other(message))
    }
}
