use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;

#[derive(Debug)]
pub(crate) struct DirectoryLock {
    file: File,
}

impl DirectoryLock {
    pub(crate) fn session(directory: &Path) -> io::Result<Self> {
        Self::acquire(
            directory,
            "editorial-session.lock",
            format!(
                "Editorial resource is already in use: {}",
                directory.display(),
            ),
        )
    }

    pub(crate) fn tool_administration(directory: &Path) -> io::Result<Self> {
        Self::acquire(
            directory,
            "tool-administration.lock",
            "Tool administration is already in progress".to_string(),
        )
    }

    pub(crate) fn human_resources(directory: &Path) -> io::Result<Self> {
        Self::acquire(
            directory,
            "human-resources.lock",
            "Human resources operation is already in progress".to_string(),
        )
    }

    fn acquire(directory: &Path, name: &str, busy_message: String) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(directory.join(name))?;

        match file.try_lock() {
            Ok(()) => Ok(Self { file }),

            Err(TryLockError::WouldBlock) => {
                Err(io::Error::new(io::ErrorKind::WouldBlock, busy_message))
            }

            Err(TryLockError::Error(error)) => Err(error),
        }
    }
}

impl Drop for DirectoryLock {
    fn drop(&mut self) {
        // The operating system releases the lock when the file closes anyway;
        // unlocking explicitly makes the lifetime of the lock visible.
        let _ = self.file.unlock();
    }
}
