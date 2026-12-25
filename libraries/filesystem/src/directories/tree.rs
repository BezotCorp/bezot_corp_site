use crate::{Directory, RelativePath, Result, File};

#[derive(Default)]
pub(crate) struct Tree {
    directories: Vec<RelativePath>,
    files: Vec<RelativePath>,
}

impl Tree {
    pub(crate) fn add_directory(&mut self, path: RelativePath) {
        self.directories.push(path);
    }

    pub(crate) fn add_file(&mut self, path: RelativePath) {
        self.files.push(path);
    }

    /// Orders entries deterministically. A directory sorts before
    /// its content.
    pub(crate) fn sort(&mut self) {
        self.directories.sort();
        self.files.sort();
    }

    pub(crate) fn into_files(self) -> Vec<RelativePath> {
        self.files
    }

    /// Recreates the directories, including empty ones, then copies
    /// the files without overwriting existing destination files.
    pub(crate) fn copy(
        &self,
        source: &Directory,
        destination: &Directory,
    ) -> Result<()> {
        for directory in &self.directories {
            destination.create_directories(directory)?;
        }

        for file in &self.files {
            File::copy_new(source, file, destination, file)?;
        }

        Ok(())
    }
}
