use std::{
    process::{ExitStatus, Stdio},
    time::Duration,
};

use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    time::timeout,
};

use crate::{Error, ProcessCommand, Result};

#[derive(Debug)]
pub struct ProcessOutput {
    status: ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

impl ProcessOutput {
    pub fn is_success(&self) -> bool {
        self.status.success()
    }

    pub fn exit_code(&self) -> Option<i32> {
        self.status.code()
    }

    pub fn stdout(&self) -> &[u8] {
        &self.stdout
    }

    pub fn stderr(&self) -> &[u8] {
        &self.stderr
    }

    pub fn require_success(self) -> Result<Self> {
        if self.is_success() {
            Ok(self)
        } else {
            Err(Error::ProcessFailed(self.status))
        }
    }

    pub fn into_stdout(self) -> Vec<u8> {
        self.stdout
    }
}

impl ProcessCommand {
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

            Ok::<ProcessOutput, Error>(ProcessOutput {
                status,
                stdout,
                stderr,
            })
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
