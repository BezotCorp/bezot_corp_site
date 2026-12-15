use std::{io, path::PathBuf, time::Duration};

use bezotcorp_site_communication::{block_on, locate_executable, ProcessCommand};

const DEADLINE: Duration = Duration::from_secs(30 * 60);
const MAXIMUM_OUTPUT_BYTES: usize = 16 * 1024 * 1024;

pub(crate) struct GitCommand {
    root: PathBuf,
}

impl GitCommand {
    pub(crate) fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub(crate) fn text(&self, args: &[&str]) -> io::Result<String> {
        String::from_utf8(self.raw(args)?)
            .map(|value| value.trim().to_string())
            .map_err(io::Error::other)
    }

    pub(crate) fn raw(&self, args: &[&str]) -> io::Result<Vec<u8>> {
        let command = ProcessCommand::new(locate_executable("BEZOTCORP_GIT", "git")?)
            .args(args)
            .current_dir(&self.root);

        let output = block_on(command.capture(b"", DEADLINE, MAXIMUM_OUTPUT_BYTES))?;

        if !output.is_success() {
            return Err(io::Error::other(format!(
                "git failed: {}",
                String::from_utf8_lossy(output.stderr()).trim(),
            )));
        }

        Ok(output.into_stdout())
    }
}
