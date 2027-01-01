use std::{io, time::Duration};

use bezotcorp_site_communication::{ProcessCommand, block_on};

const DEADLINE: Duration = Duration::from_secs(30 * 60);
const MAXIMUM_OUTPUT_BYTES: usize = 16 * 1024 * 1024;

pub(crate) struct ProcessText {
    command: ProcessCommand,
    label: &'static str,
}

impl ProcessText {
    pub(crate) fn new(command: ProcessCommand, label: &'static str) -> Self {
        Self { command, label }
    }

    pub(crate) fn run(self) -> io::Result<String> {
        let output = block_on(self.command.capture(b"", DEADLINE, MAXIMUM_OUTPUT_BYTES)).map_err(
            |error| {
                io::Error::new(
                    io::Error::from(error).kind(),
                    format!("{} could not complete", self.label),
                )
            },
        )?;

        if !output.is_success() {
            return Err(io::Error::other(format!("{} failed", self.label)));
        }

        String::from_utf8(output.into_stdout())
            .map(|value| value.trim().to_string())
            .map_err(|_| io::Error::other(format!("{} returned invalid UTF-8", self.label)))
    }
}
