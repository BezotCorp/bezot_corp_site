use std::{
    io::{self, ErrorKind, Read, Write},
    path::Path,
};

use cap_std::fs::OpenOptions;
use cap_tempfile::{TempDir, TempFile};

use crate::{Directory, EntryKind, Error, RelativePath, Result, WriteOutcome};

pub struct File;

impl File {
    pub fn remove(directory: &Directory, path: &RelativePath) -> Result<()> {
        directory.handle().remove_file(path)?;
        Ok(())
    }

    /// Atomically replaces a file after synchronizing its contents.
    ///
    /// Preserves the permissions of an existing regular file.
    /// Does not guarantee directory-entry durability after power loss.
    pub fn replace(
        directory: &Directory,
        path: &RelativePath,
        contents: &[u8],
    ) -> Result<()> {
        let parent = path.as_ref().parent().unwrap_or(Path::new(""));
        let directory = if parent.as_os_str().is_empty() {
            directory.handle().try_clone()?
        } else {
            directory.handle().open_dir(parent)?
        };

        let permissions = match directory.symlink_metadata(path.file_name()) {
            Ok(metadata) if metadata.is_file() => {
                Some(metadata.permissions())
            }
            Ok(_) => {
                return Err(Error::UnsupportedEntry(
                    path.as_ref().to_path_buf(),
                ));
            }
            Err(error) if error.kind() == ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };

        let mut temporary = TempFile::new(&directory)?;
        temporary.write_all(contents)?;

        if let Some(permissions) = permissions {
            temporary.as_file().set_permissions(permissions)?;
        }

        temporary.as_file().sync_all()?;
        temporary.replace(path.file_name())?;

        Ok(())
    }

    /// Avoids replacing identical contents without loading the existing
    /// file entirely into memory.
    ///
    /// This operation is not a compare-and-swap transaction.
    pub fn replace_if_changed(
        directory: &Directory,
        path: &RelativePath,
        contents: &[u8],
    ) -> Result<WriteOutcome> {
        match directory.handle().symlink_metadata(path) {
            Ok(metadata) if !metadata.is_file() => {
                return Err(Error::UnsupportedEntry(
                    path.as_ref().to_path_buf(),
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        match directory.handle().open(path) {
            Ok(mut file) => {
                if file.metadata()?.len() == contents.len() as u64 {
                    let mut buffer = [0_u8; 65536];
                    let mut identical = true;

                    for chunk in contents.chunks(buffer.len()) {
                        match file.read_exact(&mut buffer[..chunk.len()]) {
                            Ok(()) => {}
                            Err(error)
                                if error.kind() == ErrorKind::UnexpectedEof =>
                            {
                                identical = false;
                                break;
                            }
                            Err(error) => return Err(error.into()),
                        }

                        if buffer[..chunk.len()] != *chunk {
                            identical = false;
                            break;
                        }
                    }

                    if identical && file.read(&mut buffer[..1])? == 0 {
                        return Ok(WriteOutcome::Unchanged);
                    }
                }
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        Self::replace(directory, path, contents)?;

        Ok(WriteOutcome::Written)
    }

    /// Publishes a complete copy without overwriting an existing destination.
    ///
    /// The destination filesystem must support hard links.
    /// Unsupported operations return an error without falling back to
    /// a non-atomic publication.
    pub fn copy_new(
        directory: &Directory,
        source: &RelativePath,
        destination: &Directory,
        target: &RelativePath,
    ) -> Result<u64> {
        let mut input = directory.handle().open(source)?;

        let parent = target.as_ref().parent().unwrap_or(Path::new(""));
        let directory = if parent.as_os_str().is_empty() {
            destination.handle().try_clone()?
        } else {
            destination.handle().open_dir(parent)?
        };

        let temporary = TempDir::new_in(&directory)?;

        let mut options = OpenOptions::new();
        options.write(true).create_new(true);

        let mut output = temporary.open_with("data", &options)?;
        let size = io::copy(&mut input, &mut output)?;

        output.set_permissions(input.metadata()?.permissions())?;
        output.sync_all()?;

        drop(output);

        temporary.hard_link("data", &directory, target.file_name())?;

        Ok(size)
    }

    pub fn read(directory: &Directory, path: &RelativePath) -> Result<Vec<u8>> {
        Ok(directory.handle().read(path)?)
    }

    /// Reads a bounded regular file without allocating its entire length first.
    /// Rejects an already visible symbolic link or unsupported entry.
    pub fn read_bounded(directory: &Directory, path: &RelativePath, maximum: usize) -> Result<Vec<u8>> {
        match directory.entry_kind(path)? {
            Some(EntryKind::File) => {},
            Some(_) => return Err(Error::UnsupportedEntry(path.as_ref().to_path_buf())),
            None => return Err(io::Error::new(ErrorKind::NotFound, "File not found").into()),
        }
        let source = directory.handle().open(path)?;
        let maximum = maximum as u64;
        let limit = || io::Error::new(ErrorKind::InvalidData, "File exceeds read limit");
        if source.metadata()?.len() > maximum {
            return Err(limit().into());
        }
        let mut bytes = Vec::new();
        source.take(maximum.saturating_add(1)).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > maximum {
            return Err(limit().into());
        }
        Ok(bytes)
    }

    pub fn read_string(directory: &Directory, path: &RelativePath) -> Result<String> {
        Ok(directory.handle().read_to_string(path)?)
    }

    pub fn size(directory: &Directory, path: &RelativePath) -> Result<u64> {
        Ok(directory.handle().metadata(path)?.len())
    }
}
