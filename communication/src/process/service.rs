use std::{
    process::{ExitStatus, Stdio},
    time::Duration,
};

use process_wrap::tokio::{
    ChildWrapper,
    CommandWrap,
    KillOnDrop,
};

#[cfg(unix)]
use process_wrap::tokio::ProcessGroup;

#[cfg(windows)]
use process_wrap::tokio::JobObject;

use tokio::{
    io::AsyncWriteExt,
    time::timeout,
};

use crate::{Error, ProcessCommand, Result};

/// Owns an isolated service and its associated process group.
///
/// Descendants that explicitly escape their operating-system
/// process group are outside this ownership boundary.
pub struct ManagedService {
    child: Box<dyn ChildWrapper>,
}

impl ProcessCommand {
    /// Starts an isolated service, sends its initial input and
    /// closes stdin. Terminal output is discarded.
    ///
    /// The deadline applies to initial input delivery, not to
    /// the lifetime of the service.
    #[cfg(any(unix, windows))]
    pub async fn start_service(
        &self,
        input: &[u8],
        deadline: Duration,
    ) -> Result<ManagedService> {
        if deadline.is_zero() {
            return Err(Error::InvalidConfiguration(
                "service startup timeout must be positive",
            ));
        }

        let mut command = self.build();

        command
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        let mut command = CommandWrap::from(command);

        command.wrap(KillOnDrop);

        #[cfg(unix)]
        command.wrap(ProcessGroup::leader());

        #[cfg(windows)]
        command.wrap(JobObject);

        let child = command.spawn()?;
        let mut service = ManagedService { child };

        let mut stdin = service
            .child
            .inner_mut()
            .stdin()
            .take()
            .ok_or(Error::ChannelClosed)?;

        let operation = async {
            stdin.write_all(input).await?;
            stdin.shutdown().await?;
            Ok::<(), std::io::Error>(())
        };

        match timeout(deadline, operation).await {
            Ok(Ok(())) => {
                drop(stdin);
                Ok(service)
            }
            Ok(Err(error)) => {
                let _ = service.stop().await;
                Err(error.into())
            }
            Err(_) => {
                let _ = service.stop().await;
                Err(Error::Timeout)
            }
        }
    }
}

impl ManagedService {
    /// Checks whether the service leader has exited.
    pub fn try_wait(&mut self) -> Result<Option<ExitStatus>> {
        Ok(self.child.try_wait()?)
    }

    /// Stops the isolated process group and waits for termination.
    pub async fn stop(&mut self) -> Result<()> {
        self.child.start_kill()?;
        self.child.wait().await?;
        Ok(())
    }
}

impl Drop for ManagedService {
    fn drop(&mut self) {
        let _ = self.child.start_kill();
    }
}
