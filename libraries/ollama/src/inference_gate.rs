use std::env;
use bezotcorp_site_filesystem::FileLock;
use std::io;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

const POLL_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Debug)]
pub(crate) struct InferenceGate {
    _lock: FileLock,
}

impl InferenceGate {
    pub(crate) fn acquire() -> io::Result<Self> {
        let directory = Self::directory()?;
        bezotcorp_site_filesystem::Directory::create(&directory)?;

        let path = directory.join("inference.lock");

        loop {
            match FileLock::try_acquire(&path) {
                Ok(lock) => return Ok(Self { _lock: lock }),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(POLL_INTERVAL);
                }
                Err(error) => return Err(error),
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
