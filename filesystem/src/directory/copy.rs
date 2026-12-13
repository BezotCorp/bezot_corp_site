use crate::{Directory, RelativePath, Result};

impl Directory {
    /// Copies selected regular files into an existing destination root.
    /// Existing destination files are never overwritten.
    pub fn copy_files_to(
        &self,
        destination: &Directory,
        include: impl Fn(&RelativePath) -> bool,
    ) -> Result<()> {
        for path in self.files(include)? {
            if let Some(parent) = path.as_ref().parent()
                && !parent.as_os_str().is_empty()
            {
                destination.create_directories(
                    &RelativePath::new(parent)?,
                )?;
            }

            self.copy_new(&path, destination, &path)?;
        }

        Ok(())
    }
}
