use std::{
    ffi::OsString,
    fs::{File, TryLockError},
    io::ErrorKind,
    path::{Component, Path, PathBuf},
    process,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use cap_std::{
    ambient_authority,
    fs::{Dir, OpenOptions},
};

use crate::{Directory, Error, Result};

const OWNER_FILE: &str = ".owner-lock";
const CREATION_ATTEMPTS: usize = 64;

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// A uniquely named directory in the system temporary directory,
/// owned by its creator for as long as the value exists.
///
/// Ownership is an exclusive advisory lock on a marker file held by
/// the creator. The operating system releases it when the creator
/// terminates, so an abandoned directory can be told apart from the
/// directory of another running instance.
///
/// Dropping the value removes the directory tree on a best-effort basis.
#[derive(Debug)]
pub struct TemporaryDirectory {
    path: PathBuf,
    directory: Directory,
    parent: Dir,
    name: OsString,
    owner: File,
}

impl TemporaryDirectory {
    /// Creates a new directory whose name starts with `prefix`.
    ///
    /// The prefix must be a single plain file-name component.
    pub fn create(prefix: &str) -> Result<Self> {
        validate_prefix(prefix)?;

        let location = std::env::temp_dir();
        let parent = Dir::open_ambient_dir(&location, ambient_authority())?;

        for _ in 0..CREATION_ATTEMPTS {
            let name = OsString::from(format!(
                "{prefix}{}_{}_{}",
                process::id(),
                nanoseconds(),
                COUNTER.fetch_add(1, Ordering::Relaxed),
            ));

            match parent.create_dir(&name) {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                    continue;
                }
                Err(error) => return Err(error.into()),
            }

            let handle = parent.open_dir(&name)?;

            let mut options = OpenOptions::new();
            options.write(true).create_new(true);

            let owner = handle.open_with(OWNER_FILE, &options)?.into_std();

            match owner.try_lock() {
                Ok(()) => {
                    return Ok(Self {
                        path: location.join(&name),
                        directory: Directory::from_handle(handle),
                        parent,
                        name,
                        owner,
                    });
                }
                // A concurrent cleanup claimed this directory before its
                // creator did: it is being removed, use another name.
                Err(TryLockError::WouldBlock) => continue,
                Err(TryLockError::Error(error)) => {
                    return Err(error.into());
                }
            }
        }

        Err(Error::Io(std::io::Error::new(
            ErrorKind::AlreadyExists,
            "could not allocate a unique temporary directory",
        )))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn directory(&self) -> &Directory {
        &self.directory
    }

    /// Removes directories created by [`TemporaryDirectory::create`] with
    /// the same prefix whose owner no longer exists, and returns how
    /// many were removed.
    ///
    /// A directory owned by a running instance is never removed.
    /// A directory without an ownership marker is left untouched,
    /// because its creator may not have finished creating it.
    pub fn remove_abandoned(prefix: &str) -> Result<usize> {
        validate_prefix(prefix)?;

        let parent = Dir::open_ambient_dir(
            std::env::temp_dir(),
            ambient_authority(),
        )?;
        let mut removed = 0;

        for entry in parent.entries()? {
            let entry = entry?;
            let name = entry.file_name();

            if !name.to_string_lossy().starts_with(prefix)
                || !entry.file_type()?.is_dir()
            {
                continue;
            }

            let Ok(handle) = parent.open_dir(&name) else {
                continue;
            };

            let Ok(owner) = handle.open(OWNER_FILE) else {
                continue;
            };

            let owner = owner.into_std();

            // The lock stays held while the tree is removed, so a
            // creator that picked this name concurrently cannot claim it.
            if owner.try_lock().is_ok()
                && parent.remove_dir_all(&name).is_ok()
            {
                removed += 1;
            }
        }

        Ok(removed)
    }
}

impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = self.parent.remove_dir_all(&self.name);
        let _ = self.owner.unlock();
    }
}

fn validate_prefix(prefix: &str) -> Result<()> {
    let mut components = Path::new(prefix).components();

    match (components.next(), components.next()) {
        (Some(Component::Normal(_)), None) => Ok(()),
        _ => Err(Error::InvalidPath(PathBuf::from(prefix))),
    }
}

fn nanoseconds() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default()
}
