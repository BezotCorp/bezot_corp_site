use std::{io, path::Path};

use cap_std::fs::OpenOptions;
use cap_tempfile::TempDir;

use crate::{Directory, RelativePath, Result};

impl Directory {
    /// Publishes a complete copy without overwriting an existing destination.
    ///
    /// The destination filesystem must support hard links.
    /// Unsupported operations return an error without falling back to
    /// a non-atomic publication.
    pub fn copy_new(
        &self,
        source: &RelativePath,
        destination: &Directory,
        target: &RelativePath,
    ) -> Result<u64> {
        let mut input = self.handle().open(source)?;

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
}
