use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;

#[derive(Debug)]
pub(crate) struct SessionLock {
    _file: File,
}

impl SessionLock {
    pub(crate) fn acquire(
        directory: &Path,
    ) -> io::Result<Self> {
        let path = directory.join("editorial-session.lock");

        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)?;

        match file.try_lock() {
            Ok(()) => Ok(Self { _file: file }),

            Err(TryLockError::WouldBlock) => {
                Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    format!(
                        "Editorial resource is already in use: {}",
                        directory.display(),
                    ),
                ))
            }

            Err(TryLockError::Error(error)) => Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;

    use bezotcorp_site_common::new_uuid;

    use crate::collaborators::session_lock::SessionLock;

    #[test]
    fn rejects_concurrent_access_and_allows_reacquisition()
        -> io::Result<()>
    {
        let directory = std::env::temp_dir().join(
            format!("editorial-lock-{}", new_uuid()),
        );

        fs::create_dir(&directory)?;

        let result = (|| -> io::Result<()> {
            let first = SessionLock::acquire(&directory)?;

            let error = SessionLock::acquire(&directory)
                .expect_err("Concurrent acquisition must fail");

            assert_eq!(
                error.kind(),
                io::ErrorKind::WouldBlock,
            );

            drop(first);

            let second = SessionLock::acquire(&directory)?;

            drop(second);

            Ok(())
        })();

        fs::remove_dir_all(&directory)?;

        result
    }
}
