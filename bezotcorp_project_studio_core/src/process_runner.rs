use std::{io, path::PathBuf, time::Duration};

use bezotcorp_site_communication::{Error, ProcessCommand, block_on};

/// Runs `program` with inherited terminal streams. Without a deadline it
/// runs until it exits, as a preview server does.
pub(crate) fn run_command(
    program: PathBuf,
    args: Vec<String>,
    deadline: Option<Duration>,
) -> io::Result<()> {
    let line = format!("{} {}", program.display(), args.join(" "));
    let command = ProcessCommand::new(program).args(args);

    let result = match deadline {
        Some(deadline) => block_on(command.run(deadline)),
        None => block_on(command.run_until_exit()),
    };

    result.map_err(|error| failure(&line, error))
}

fn failure(command: &str, error: Error) -> io::Error {
    match error {
        Error::ProcessFailed(status) => io::Error::other(match status.code() {
            Some(code) => format!("{command} exited with status {code}"),
            None => format!("{command} was terminated by a signal"),
        }),
        Error::Timeout => io::Error::new(
            io::ErrorKind::TimedOut,
            format!("{command} did not finish in time"),
        ),
        error => {
            let error = io::Error::from(error);

            io::Error::new(error.kind(), format!("could not start {command}: {error}"))
        }
    }
}
