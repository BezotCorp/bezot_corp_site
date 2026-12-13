use crate::{Directory, Error, RelativePath, Result};

impl Directory {
    /// Returns regular files in deterministic order.
    /// Symbolic links and special files are rejected.
    pub fn files(
        &self,
        include: impl Fn(&RelativePath) -> bool,
    ) -> Result<Vec<RelativePath>> {
        let mut files = Vec::new();

        self.collect_files(None, &include, &mut files)?;
        files.sort();

        Ok(files)
    }

    fn collect_files(
        &self,
        prefix: Option<&RelativePath>,
        include: &impl Fn(&RelativePath) -> bool,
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
                self.open_directory(&name)?
                    .collect_files(Some(&path), include, files)?;
            } else if kind.is_file() {
                files.push(path);
            } else {
                return Err(Error::UnsupportedEntry(
                    path.as_ref().to_path_buf(),
                ));
            }
        }

        Ok(())
    }
}
