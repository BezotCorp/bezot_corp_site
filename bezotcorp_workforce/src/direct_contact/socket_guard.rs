use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, Read, Seek, SeekFrom, Write},
    os::unix::{
        fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt},
        net::UnixListener,
    },
    path::{Path, PathBuf},
};

use crate::direct_contact::storage::Storage;

/// Owns the socket pathname independently of the private storage root.
/// Only a socket whose device and inode match our durable marker may be
/// removed after interruption, and only while holding its lifetime lock.
pub(crate) struct SocketGuard {
    path: PathBuf,
    owner: u32,
    device: u64,
    inode: u64,
    lock: File,
}

impl SocketGuard {
    pub(crate) fn bind(path: &Path) -> io::Result<(UnixListener, Self)> {
        let parent = path
            .parent()
            .ok_or_else(|| io::Error::other("Missing socket directory"))?;
        let owner = parent.symlink_metadata()?.uid();
        Storage::require_directory(parent, owner)?;
        let mut lock_name = path
            .file_name()
            .ok_or_else(|| io::Error::other("Missing socket filename"))?
            .to_os_string();
        lock_name.push(".lock");
        let lock_path = parent.join(lock_name);
        match Storage::require_file(&lock_path, owner, true) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        let mut lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(&lock_path)?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Err(io::Error::new(
                    io::ErrorKind::AddrInUse,
                    "Private socket already in use",
                ));
            }
            Err(TryLockError::Error(error)) => return Err(error),
        }
        Storage::require_file(&lock_path, owner, true)?;

        match path.symlink_metadata() {
            Ok(metadata) => {
                if !metadata.file_type().is_socket() || metadata.uid() != owner {
                    return Err(io::Error::other("Untrusted existing private socket"));
                }
                let mut marker = String::new();
                (&mut lock).take(129).read_to_string(&mut marker)?;
                if marker.trim() != Self::marker(metadata.dev(), metadata.ino()) {
                    return Err(io::Error::new(
                        io::ErrorKind::AddrInUse,
                        "Unrecognized existing private socket",
                    ));
                }
                fs::remove_file(path)?;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }

        // Clear any previous marker durably before binding a replacement.
        lock.set_len(0)?;
        lock.seek(SeekFrom::Start(0))?;
        lock.sync_all()?;

        let listener = UnixListener::bind(path)?;
        let metadata = path.symlink_metadata()?;
        if !metadata.file_type().is_socket() || metadata.uid() != owner {
            return Err(io::Error::other("Unexpected private socket owner"));
        }
        let mut guard = Self {
            path: path.to_path_buf(),
            owner,
            device: metadata.dev(),
            inode: metadata.ino(),
            lock,
        };
        fs::set_permissions(path, fs::Permissions::from_mode(0o660))?;
        let marker = Self::marker(guard.device, guard.inode);
        guard.lock.write_all(marker.as_bytes())?;
        guard.lock.sync_all()?;
        bezotcorp_site_filesystem::Directory::sync(parent)?;
        Ok((listener, guard))
    }

    fn marker(device: u64, inode: u64) -> String {
        format!("{device}:{inode}")
    }
}

impl Drop for SocketGuard {
    fn drop(&mut self) {
        if let Ok(metadata) = self.path.symlink_metadata()
            && metadata.file_type().is_socket()
            && metadata.uid() == self.owner
            && metadata.dev() == self.device
            && metadata.ino() == self.inode
        {
            let _ = fs::remove_file(&self.path);
        }
    }
}
