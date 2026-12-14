use std::{collections::BTreeMap, io, path::PathBuf};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, RelativePath, File};

use crate::confined_directory::reject_symbolic_links;

/// The files a finalization produces, held in memory until every one of them
/// is known to be valid: a route that cannot be written must not leave a
/// half-written production directory behind.
pub(crate) struct FinalizedFiles {
    files: BTreeMap<RelativePath, String>,
}

impl FinalizedFiles {
    pub(crate) fn new() -> Self {
        Self {
            files: BTreeMap::new(),
        }
    }

    /// `relative_path` must stay inside the production directory and must not
    /// have been added already.
    pub(crate) fn add(&mut self, relative_path: PathBuf, contents: String) -> io::Result<()> {
        let relative = RelativePath::new(&relative_path).map_err(|_| {
            invalid_data(format!(
                "\"{}\" would be written outside the production directory",
                relative_path.display()
            ))
        })?;

        if self.files.contains_key(&relative) {
            return Err(invalid_data(format!(
                "\"{}\" would be written twice",
                relative_path.display()
            )));
        }

        self.files.insert(relative, contents);

        Ok(())
    }

    /// Each file is replaced atomically and only when its content changes.
    /// The set of files is not one transaction.
    pub(crate) fn write_into(&self, dist: &Directory) -> io::Result<()> {
        for relative_path in self.files.keys() {
            reject_symbolic_links(dist, relative_path, "production output")?;
        }

        for (relative_path, contents) in &self.files {
            if let Some(parent) = relative_path.as_ref().parent()
                && !parent.as_os_str().is_empty()
            {
                dist.create_directories(&RelativePath::new(parent)?)?;
            }

            File::replace_if_changed(&dist, relative_path, contents.as_bytes())?;
        }

        Ok(())
    }
}
