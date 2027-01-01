use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
};

use cap_std::{ambient_authority, fs::Dir};

use crate::{
    EntryKind, Error, File, RelativePath, Result,
    UnsupportedEntryPolicy,
};
use crate::directories::Tree;

#[derive(Debug)]
pub struct Directory {
    handle: Dir,
}

impl Directory {
    /// Opens an explicitly trusted filesystem root.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Ok(Self {
            handle: Dir::open_ambient_dir(path, ambient_authority())?,
        })
    }

    /// Synchronizes directory entries on Unix.
    ///
    /// On other platforms, directory-entry durability is not guaranteed.
    pub fn sync(path: impl AsRef<Path>) -> Result<()> {
        #[cfg(unix)]
        std::fs::File::open(path.as_ref())?.sync_all()?;

        #[cfg(not(unix))]
        let _ = path;

        Ok(())
    }

    /// Creates an explicitly trusted external directory and its parents.
    pub fn create(path: impl AsRef<Path>) -> Result<()> {
        std::fs::create_dir_all(path)?;
        Ok(())
    }

    pub fn open_directory(&self, path: &RelativePath) -> Result<Self> {
        Ok(Self {
            handle: self.handle.open_dir(path)?,
        })
    }

    pub fn create_directories(&self, path: &RelativePath) -> Result<()> {
        self.handle.create_dir_all(path)?;
        Ok(())
    }

    pub(crate) fn from_handle(handle: Dir) -> Self {
        Self { handle }
    }

    pub(crate) fn handle(&self) -> &Dir {
        &self.handle
    }

    pub fn remove_directory_tree(&self, path: &RelativePath) -> Result<()> {
        self.handle.remove_dir_all(path)?;
        Ok(())
    }

    /// Removes empty ancestors without removing the root itself.
    pub fn prune_empty_directories(&self, path: &RelativePath) -> Result<()> {
        let mut current = Some(path.as_ref());

        while let Some(directory) = current {
            if directory.as_os_str().is_empty() {
                break;
            }

            match self.handle.remove_dir(directory) {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::DirectoryNotEmpty => {
                    break;
                }
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }

            current = directory.parent();
        }

        Ok(())
    }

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
                destination.create_directories(&RelativePath::new(parent)?)?;
            }

            File::copy_new(self, &path, destination, &path)?;
        }

        Ok(())
    }

    /// Copies a directory tree into an existing destination root,
    /// including empty directories.
    ///
    /// Existing destination files are never overwritten.
    /// An excluded directory is neither created nor entered.
    /// The copy is not a transaction: a failure leaves the
    /// already copied entries in place.
    pub fn copy_tree_to(
        &self,
        destination: &Directory,
        include: impl Fn(&RelativePath) -> bool,
        policy: UnsupportedEntryPolicy,
    ) -> Result<()> {
        self.tree(include, policy)?.copy(self, destination)
    }

    /// Returns regular files in deterministic order.
    pub fn files(&self, include: impl Fn(&RelativePath) -> bool) -> Result<Vec<RelativePath>> {
        self.files_with_policy(include, UnsupportedEntryPolicy::Reject)
    }

    /// Traverses regular files without following symbolic links
    /// encountered during enumeration.
    pub fn files_with_policy(
        &self,
        include: impl Fn(&RelativePath) -> bool,
        policy: UnsupportedEntryPolicy,
    ) -> Result<Vec<RelativePath>> {
        Ok(self.tree(include, policy)?.into_files())
    }

    /// Enumerates directories, including empty ones, and regular files
    /// in deterministic order. A directory always precedes its content.
    ///
    /// An excluded directory is not entered.
    pub(crate) fn tree(
        &self,
        include: impl Fn(&RelativePath) -> bool,
        policy: UnsupportedEntryPolicy,
    ) -> Result<Tree> {
        let mut tree = Tree::default();

        self.collect(None, &include, policy, &mut tree)?;

        tree.sort();

        Ok(tree)
    }

    fn collect(
        &self,
        prefix: Option<&RelativePath>,
        include: &impl Fn(&RelativePath) -> bool,
        policy: UnsupportedEntryPolicy,
        tree: &mut Tree,
    ) -> Result<()> {
        for entry in self.handle.entries()? {
            let entry = entry?;
            let name = RelativePath::new(entry.file_name())?;
            let path = match prefix {
                Some(prefix) => prefix.join(&name),
                None => name.clone(),
            };

            if !include(&path) {
                continue;
            }

            let kind = entry.file_type()?;

            if kind.is_dir() {
                tree.add_directory(path.clone());

                self.open_directory(&name)?
                    .collect(Some(&path), include, policy, tree)?;
            } else if kind.is_file() {
                tree.add_file(path);
            } else if policy == UnsupportedEntryPolicy::Reject {
                return Err(Error::UnsupportedEntry(path.as_ref().to_path_buf()));
            }
        }

        Ok(())
    }

    /// Inspects an entry without following its final symbolic link.
    pub fn entry_kind(&self, path: &RelativePath) -> Result<Option<EntryKind>> {
        match self.handle.symlink_metadata(path) {
            Ok(metadata) => Ok(Some(metadata.file_type().into())),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// Rejects existing symbolic links along a relative path.
    ///
    /// This is a validation operation, not a filesystem transaction.
    pub fn reject_symbolic_links(&self, path: &RelativePath) -> Result<()> {
        let mut prefix = PathBuf::new();

        for component in path.as_ref().components() {
            prefix.push(component.as_os_str());
            let relative = RelativePath::new(&prefix)?;

            match self.entry_kind(&relative)? {
                Some(kind) => kind.reject_symbolic_link(&relative)?,
                None => break,
            }
        }

        Ok(())
    }
}
