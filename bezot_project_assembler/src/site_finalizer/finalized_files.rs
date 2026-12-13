use std::{
    collections::BTreeMap,
    fs, io,
    path::{Component, Path, PathBuf},
};

use common::invalid_data;

/// The files a finalization produces, held in memory until every one of them
/// is known to be valid: a route that cannot be written must not leave a
/// half-written production directory behind.
pub(crate) struct FinalizedFiles {
    files: BTreeMap<PathBuf, String>,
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
        if !is_confined(&relative_path) {
            return Err(invalid_data(format!(
                "\"{}\" would be written outside the production directory",
                relative_path.display()
            )));
        }

        if self.files.contains_key(&relative_path) {
            return Err(invalid_data(format!(
                "\"{}\" would be written twice",
                relative_path.display()
            )));
        }

        self.files.insert(relative_path, contents);

        Ok(())
    }

    pub(crate) fn write_into(&self, dist_dir: &Path) -> io::Result<()> {
        reject_symlink(dist_dir)?;

        for relative_path in self.files.keys() {
            let mut destination = dist_dir.to_path_buf();

            for component in relative_path.components() {
                destination.push(component.as_os_str());
                reject_symlink(&destination)?;
            }
        }

        for (relative_path, contents) in &self.files {
            let path = dist_dir.join(relative_path);

            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }

            fs::write(path, contents)?;
        }

        Ok(())
    }
}

fn reject_symlink(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            Err(invalid_data(format!(
                "symbolic link in production output: {}",
                path.display()
            )))
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// Relative, made only of plain names: no root, no drive, no `.` or `..`.
fn is_confined(relative_path: &Path) -> bool {
    relative_path.components().next().is_some()
        && relative_path
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}
