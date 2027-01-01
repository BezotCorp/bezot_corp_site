use bezotcorp_site_filesystem::FileLock;
use std::io;
use std::path::Path;

#[derive(Debug)]
pub(crate) struct DirectoryLock {
    _lock: FileLock,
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

    /// Waits for its turn: attention is only held for the time of a small
    /// file, and an event must not be lost because another one arrives.
    pub(crate) fn attention(directory: &Path) -> io::Result<Self> {
        let lock = FileLock::acquire(&directory.join("attention.lock"))?;
        Ok(Self { _lock: lock })
    }

    fn acquire(directory: &Path, name: &str, busy_message: String) -> io::Result<Self> {
        match FileLock::try_acquire(&directory.join(name)) {
            Ok(lock) => Ok(Self { _lock: lock }),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                Err(io::Error::new(io::ErrorKind::WouldBlock, busy_message))
            }
            Err(error) => Err(error),
        }
    }
}
