use std::{process::Stdio, time::Duration};

use serde::{Serialize, de::DeserializeOwned};
use tokio::{
    io::{AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout},
    time::timeout,
};

use crate::{Error, ProcessCommand, Result};

use crate::ipc::framing::{decode, encode};

/// A sequential request/reply session using newline-delimited JSON.
///
/// Standard output is reserved for protocol messages.
/// Standard error is inherited for diagnostics.
pub struct JsonSession {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    deadline: Duration,
    maximum_message_bytes: usize,
    usable: bool,
}

impl JsonSession {
    pub fn start(
        command: &ProcessCommand,
        deadline: Duration,
        maximum_message_bytes: usize,
    ) -> Result<Self> {
        if deadline.is_zero() || maximum_message_bytes == 0 {
            return Err(Error::InvalidConfiguration(
                "session timeout and message limit must be positive",
            ));
        }

        let mut child = command
            .build()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;

        let stdin = child.stdin.take().ok_or(Error::ChannelClosed)?;
        let stdout = child.stdout.take().ok_or(Error::ChannelClosed)?;

        Ok(Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
            deadline,
            maximum_message_bytes,
            usable: true,
        })
    }

    /// Receives an initial handshake or unsolicited protocol message.
    pub async fn receive<T: DeserializeOwned>(&mut self) -> Result<T> {
        if !self.usable {
            return Err(Error::SessionClosed);
        }

        self.usable = false;

        let result = timeout(
            self.deadline,
            decode(&mut self.stdout, self.maximum_message_bytes),
        )
        .await
        .map_err(|_| Error::Timeout)
        .and_then(|result| result);

        self.complete(result).await
    }

    /// Applies a single deadline to sending and receiving the message.
    ///
    /// An interrupted or failed exchange invalidates the session.
    pub async fn request<Q, R>(&mut self, request: &Q) -> Result<R>
    where
        Q: Serialize + ?Sized,
        R: DeserializeOwned,
    {
        if !self.usable {
            return Err(Error::SessionClosed);
        }

        let message = encode(request, self.maximum_message_bytes)?;

        self.usable = false;

        let operation = async {
            self.stdin.write_all(&message).await?;
            self.stdin.flush().await?;

            decode(&mut self.stdout, self.maximum_message_bytes).await
        };

        let result = timeout(self.deadline, operation)
            .await
            .map_err(|_| Error::Timeout)
            .and_then(|result| result);

        self.complete(result).await
    }

    async fn complete<T>(&mut self, result: Result<T>) -> Result<T> {
        match result {
            Ok(value) => {
                self.usable = true;
                Ok(value)
            }
            Err(error) => {
                self.child.kill().await?;
                Err(error)
            }
        }
    }

    /// Closes the input stream and waits for a successful process exit.
    pub async fn finish(mut self) -> Result<()> {
        if !self.usable {
            return Err(Error::SessionClosed);
        }

        let operation = async {
            self.stdin.shutdown().await?;
            drop(self.stdin);

            Ok::<_, Error>(self.child.wait().await?)
        };

        match timeout(self.deadline, operation).await {
            Ok(Ok(status)) if status.success() => Ok(()),
            Ok(Ok(status)) => Err(Error::ProcessFailed(status)),
            Ok(Err(error)) => Err(error),
            Err(_) => {
                self.child.kill().await?;
                Err(Error::Timeout)
            }
        }
    }

    pub async fn terminate(mut self) -> Result<()> {
        self.child.kill().await?;
        Ok(())
    }
}
