use std::{
    ffi::{OsStr, OsString},
    path::PathBuf,
    process::{ExitStatus, Stdio},
    time::Duration,
};

use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    process::Command,
    time::timeout,
};

use crate::{Error, ProcessOutput, Result};

#[derive(Debug, Clone)]
pub struct ProcessCommand {
    program: OsString,
    arguments: Vec<OsString>,
    working_directory: Option<PathBuf>,
    environment: Vec<(OsString, OsString)>,
}

impl ProcessCommand {
    pub fn new(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
            arguments: Vec::new(),
            working_directory: None,
            environment: Vec::new(),
        }
    }

    pub fn arg(mut self, argument: impl Into<OsString>) -> Self {
        self.arguments.push(argument.into());
        self
    }

    pub fn args<I, S>(mut self, arguments: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        self.arguments.extend(arguments.into_iter().map(Into::into));
        self
    }

    pub fn current_dir(mut self, directory: impl Into<PathBuf>) -> Self {
        self.working_directory = Some(directory.into());
        self
    }

    pub fn env(
        mut self,
        name: impl AsRef<OsStr>,
        value: impl AsRef<OsStr>,
    ) -> Self {
        self.environment.push((
            name.as_ref().to_owned(),
            value.as_ref().to_owned(),
        ));
        self
    }

    pub(crate) fn build(&self) -> Command {
        let mut command = Command::new(&self.program);

        command
            .args(&self.arguments)
            .envs(self.environment.iter().map(|(key, value)| (key, value)))
            .kill_on_drop(true);

        if let Some(directory) = &self.working_directory {
            command.current_dir(directory);
        }

        command
    }

    /// Runs an interactive command or persistent service until exit.
    pub async fn run_until_exit(&self) -> Result<()> {
        let mut child = self.build().spawn()?;
        let status = child.wait().await?;

        if status.success() {
            Ok(())
        } else {
            Err(Error::ProcessFailed(status))
        }
    }

    /// Executes a process with inherited terminal streams.
    pub async fn run(&self, deadline: Duration) -> Result<()> {
        if deadline.is_zero() {
            return Err(Error::InvalidConfiguration(
                "process timeout must be positive",
            ));
        }

        let mut child = self.build().spawn()?;

        let status = match timeout(deadline, child.wait()).await {
            Ok(result) => result?,
            Err(_) => {
                let _ = child.kill().await;
                return Err(Error::Timeout);
            }
        };

        if status.success() {
            Ok(())
        } else {
            Err(Error::ProcessFailed(status))
        }
    }

    /// Sends input and drains both output streams concurrently.
    ///
    /// The output limit applies independently to stdout and stderr.
    pub async fn capture(
        &self,
        input: &[u8],
        deadline: Duration,
        maximum_output_bytes: usize,
    ) -> Result<ProcessOutput> {
        if deadline.is_zero() || maximum_output_bytes == 0 {
            return Err(Error::InvalidConfiguration(
                "process timeout and output limit must be positive",
            ));
        }

        let mut child = self
            .build()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;

        let mut stdin = child.stdin.take().ok_or(Error::ChannelClosed)?;
        let stdout = child.stdout.take().ok_or(Error::ChannelClosed)?;
        let stderr = child.stderr.take().ok_or(Error::ChannelClosed)?;

        let operation = async {
            let send = async {
                stdin.write_all(input).await?;
                stdin.shutdown().await?;
                drop(stdin);
                Ok::<(), Error>(())
            };

            let wait = async {
                Ok::<ExitStatus, Error>(child.wait().await?)
            };

            let (_, stdout, stderr, status) = tokio::try_join!(
                send,
                read_bounded(stdout, maximum_output_bytes),
                read_bounded(stderr, maximum_output_bytes),
                wait,
            )?;

            Ok::<ProcessOutput, Error>(ProcessOutput::new(status, stdout, stderr))
        };

        match timeout(deadline, operation).await {
            Ok(Ok(output)) => Ok(output),
            Ok(Err(error)) => {
                let _ = child.kill().await;
                Err(error)
            }
            Err(_) => {
                let _ = child.kill().await;
                Err(Error::Timeout)
            }
        }
    }
}

async fn read_bounded(
    mut reader: impl AsyncRead + Unpin,
    limit: usize,
) -> Result<Vec<u8>> {
    let mut output = Vec::new();
    let mut buffer = [0_u8; 8192];

    loop {
        let count = reader.read(&mut buffer).await?;

        if count == 0 {
            return Ok(output);
        }

        if count > limit.saturating_sub(output.len()) {
            return Err(Error::MessageTooLarge(limit));
        }

        output.extend_from_slice(&buffer[..count]);
    }
}
