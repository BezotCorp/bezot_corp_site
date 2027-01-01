use std::io;
use std::path::{Path, PathBuf};

use bezotcorp_site_filesystem::{Directory, EntryKind, RelativePath};

use crate::confined_directory::reject_symbolic_links;
use crate::project_config::ProjectConfig;
use crate::project_file::ProjectFile;

#[derive(Debug)]
pub(crate) struct ProjectSnapshot {
    pub(crate) project_root: PathBuf,
    pub(crate) files: Vec<ProjectFile>,
}

impl ProjectSnapshot {
    pub(crate) fn scan_project(project_root: &Path, config: &ProjectConfig) -> io::Result<Self> {
        let canonical_project_root =
            bezotcorp_site_filesystem::PathOperations::canonicalize(project_root)?;
        let project = Directory::open(&canonical_project_root)?;
        let mut files = Vec::new();

        for input_root in &config.input_roots {
            let root = RelativePath::new(input_root)?;

            reject_symbolic_links(&project, &root, "project input")?;

            if project.entry_kind(&root)? != Some(EntryKind::Directory) {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!(
                        "input root does not exist: {}",
                        canonical_project_root.join(input_root).display()
                    ),
                ));
            }

            ProjectFile::collect_files(&project, &root, config, &mut files)?;
        }

        for build_file in &config.build_files {
            let path = RelativePath::new(build_file)?;

            reject_symbolic_links(&project, &path, "project input")?;

            if project.entry_kind(&path)? == Some(EntryKind::File) {
                files.push(ProjectFile::read_file(&project, &path)?);
            }
        }

        files.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));

        Ok(Self {
            project_root: canonical_project_root,
            files,
        })
    }
}
