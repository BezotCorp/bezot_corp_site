use std::{
    ffi::OsString,
    fs::File,
    io::{ErrorKind, Read},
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
const COORDINATION_FILE: &str = ".bezotcorp-filesystem-temporary-lock";
const CLEANUP_FILE: &str = ".bezotcorp-filesystem-cleanup-journal";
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
    directory: Option<Directory>,
    parent: Dir,
    name: OsString,
    owner: Option<File>,
}

impl TemporaryDirectory {
    /// Creates a new directory whose name starts with `prefix`.
    ///
    /// The prefix must be a single plain file-name component.
    pub fn create(prefix: &str) -> Result<Self> {
        validate_prefix(prefix)?;

        let location = std::env::temp_dir();
        let parent = Dir::open_ambient_dir(&location, ambient_authority())?;
        let _coordination = lock_coordination(&parent)?;
        resume_cleanup(&parent)?;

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

            owner.lock()?;

            return Ok(Self {
                path: location.join(&name),
                directory: Some(Directory::from_handle(handle)),
                parent,
                name,
                owner: Some(owner),
            });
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
        self.directory.as_ref().expect("temporary directory is being dropped")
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
        let _coordination = lock_coordination(&parent)?;
        let mut removed = usize::from(
            resume_cleanup(&parent)?
                .is_some_and(|name| name.starts_with(prefix)),
        );

        let names = parent.entries()?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<std::io::Result<Vec<_>>>()?;

        for name in names {
            let metadata = match parent.symlink_metadata(&name) {
                Ok(metadata) => metadata,
                Err(error) if error.kind() == ErrorKind::NotFound => continue,
                Err(error) => return Err(error.into()),
            };

            if !metadata.is_dir() {
                continue;
            }

            let name_string = name.to_string_lossy();

            if !name_string.starts_with(prefix) {
                continue;
            }

            let Ok(handle) = parent.open_dir(&name) else {
                continue;
            };

            let mut options = OpenOptions::new();
            options.read(true).write(true);

            let Ok(owner) = handle.open_with(OWNER_FILE, &options) else {
                continue;
            };

            let owner = owner.into_std();

            if owner.try_lock().is_err() {
                continue;
            }

            drop(owner);
            drop(handle);

            remove_owned_directory(&parent, &name)?;
            removed += 1;
        }

        Ok(removed)
    }
}

impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let Ok(_coordination) = lock_coordination(&self.parent) else {
            return;
        };

        if resume_cleanup(&self.parent).is_err() {
            return;
        }

        drop(self.directory.take());
        drop(self.owner.take());

        let _ = remove_owned_directory(&self.parent, &self.name);
    }
}

fn lock_coordination(parent: &Dir) -> Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true);

    let file = parent.open_with(COORDINATION_FILE, &options)?.into_std();

    file.lock()?;

    Ok(file)
}

fn remove_owned_directory(parent: &Dir, name: &OsString) -> Result<()> {
    let name = name.to_str().ok_or_else(|| {
        Error::InvalidPath(PathBuf::from(name))
    })?;

    validate_prefix(name)?;

    let directory = Directory::from_handle(parent.try_clone()?);
    let journal = crate::RelativePath::new(CLEANUP_FILE)?;

    crate::File::replace(&directory, &journal, name.as_bytes())?;

    drop(directory);

    resume_cleanup(parent)?;

    Ok(())
}

fn resume_cleanup(parent: &Dir) -> Result<Option<String>> {
    let mut journal = match parent.open(CLEANUP_FILE) {
        Ok(journal) => journal,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Ok(None);
        }
        Err(error) => return Err(error.into()),
    };

    let mut name = String::new();
    journal.read_to_string(&mut name)?;

    drop(journal);

    if name.is_empty() {
        parent.remove_file(CLEANUP_FILE)?;
        return Ok(None);
    }

    validate_prefix(&name)?;

    match parent.symlink_metadata(&name) {
        Ok(metadata) if metadata.is_dir() => {
            parent.remove_dir_all(&name)?;
        }
        Ok(_) => {
            return Err(Error::InvalidPath(PathBuf::from(name)));
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }

    parent.remove_file(CLEANUP_FILE)?;

    Ok(Some(name))
}

fn validate_prefix(prefix: &str) -> Result<()> {
    let path = Path::new(prefix);
    let mut components = path.components();

    match (components.next(), components.next()) {
        (Some(Component::Normal(name)), None)
            if name == path.as_os_str() =>
        {
            Ok(())
        }
        _ => Err(Error::InvalidPath(path.to_path_buf())),
    }
}

fn nanoseconds() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default()
}
