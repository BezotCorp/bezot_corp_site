use std::env;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

const POLL_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Debug)]
pub(crate) struct InferenceGate {
    file: File,
}

impl Drop for InferenceGate {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

impl InferenceGate {
    pub(crate) fn acquire() -> io::Result<Self> {
        let directory = Self::directory()?;
        fs::create_dir_all(&directory)?;

        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(directory.join("inference.lock"))?;

        loop {
            match file.try_lock() {
                Ok(()) => return Ok(Self { file: file }),
                Err(TryLockError::WouldBlock) => {
                    thread::sleep(POLL_INTERVAL);
                }
                Err(TryLockError::Error(error)) => return Err(error),
            }
        }
    }

    fn directory() -> io::Result<PathBuf> {
        if let Some(value) = env::var_os("BEZOTCORP_OLLAMA_HOME") {
            return Ok(PathBuf::from(value));
        }

        if let Some(value) = env::var_os("HOME") {
            return Ok(PathBuf::from(value)
                .join(".bezotcorp")
                .join("ollama"));
        }

        if let Some(value) = env::var_os("USERPROFILE") {
            return Ok(PathBuf::from(value)
                .join(".bezotcorp")
                .join("ollama"));
        }

        match (env::var_os("HOMEDRIVE"), env::var_os("HOMEPATH")) {
            (Some(drive), Some(path)) => {
                let mut home = PathBuf::from(drive);
                home.push(path);
                Ok(home.join(".bezotcorp").join("ollama"))
            }
            _ => Err(io::Error::other(
                "Unable to locate the user home directory",
            )),
        }
    }
}
