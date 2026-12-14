use crate::{Directory, Error, RelativePath, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsupportedEntryPolicy {
    Reject,
    Skip,
}

impl Directory {
    /// Returns regular files in deterministic order.
    pub fn files(
        &self,
        include: impl Fn(&RelativePath) -> bool,
    ) -> Result<Vec<RelativePath>> {
        self.files_with_policy(
            include,
            UnsupportedEntryPolicy::Reject,
        )
    }

    /// Traverses regular files without following symbolic links
    /// encountered during enumeration.
    pub fn files_with_policy(
        &self,
        include: impl Fn(&RelativePath) -> bool,
        policy: UnsupportedEntryPolicy,
    ) -> Result<Vec<RelativePath>> {
        let mut files = Vec::new();

        self.collect_files(
            None,
            &include,
            policy,
            &mut files,
        )?;

        files.sort();
        Ok(files)
    }

    fn collect_files(
        &self,
        prefix: Option<&RelativePath>,
        include: &impl Fn(&RelativePath) -> bool,
        policy: UnsupportedEntryPolicy,
        files: &mut Vec<RelativePath>,
    ) -> Result<()> {
        for entry in self.handle().entries()? {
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
                self.open_directory(&name)?.collect_files(
                    Some(&path),
                    include,
                    policy,
                    files,
                )?;
            } else if kind.is_file() {
                files.push(path);
            } else if policy == UnsupportedEntryPolicy::Reject {
                return Err(Error::UnsupportedEntry(
                    path.as_ref().to_path_buf(),
                ));
            }
        }

        Ok(())
    }
}
