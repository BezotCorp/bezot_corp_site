use std::io::ErrorKind;

use crate::{Directory, RelativePath, Result};

impl Directory {
    pub fn remove_file(&self, path: &RelativePath) -> Result<()> {
        self.handle().remove_file(path)?;
        Ok(())
    }

    pub fn remove_directory_tree(
        &self,
        path: &RelativePath,
    ) -> Result<()> {
        self.handle().remove_dir_all(path)?;
        Ok(())
    }

    /// Removes empty ancestors without removing the root itself.
    pub fn prune_empty_directories(
        &self,
        path: &RelativePath,
    ) -> Result<()> {
        let mut current = Some(path.as_ref());

        while let Some(directory) = current {
            if directory.as_os_str().is_empty() {
                break;
            }

            match self.handle().remove_dir(directory) {
                Ok(()) => {}
                Err(error)
                    if error.kind() == ErrorKind::DirectoryNotEmpty =>
                {
                    break;
                }
                Err(error)
                    if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }

            current = directory.parent();
        }

        Ok(())
    }
}
