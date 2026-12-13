use std::{
    io::{ErrorKind, Write},
    path::Path,
};

use cap_tempfile::TempFile;

use crate::{Directory, RelativePath, Result};

impl Directory {
    /// Atomically replaces a file after synchronizing its contents.
    ///
    /// Preserves the permissions of an existing regular file.
    /// Does not guarantee directory-entry durability after power loss.
    pub fn replace(
        &self,
        path: &RelativePath,
        contents: &[u8],
    ) -> Result<()> {
        let parent = path.as_ref().parent().unwrap_or(Path::new(""));
        let directory = if parent.as_os_str().is_empty() {
            self.handle().try_clone()?
        } else {
            self.handle().open_dir(parent)?
        };

        let permissions = match directory.symlink_metadata(path.file_name()) {
            Ok(metadata) if metadata.is_file() => {
                Some(metadata.permissions())
            }
            Ok(_) => {
                return Err(crate::Error::UnsupportedEntry(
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
}
