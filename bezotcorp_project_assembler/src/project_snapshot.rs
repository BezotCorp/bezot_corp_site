use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::project_config::ProjectConfig;
use crate::project_file::ProjectFile;

#[derive(Debug)]
pub(crate) struct ProjectSnapshot {
    pub(crate) project_root: PathBuf,
    pub(crate) files: Vec<ProjectFile>,
}

impl ProjectSnapshot {
    pub(crate) fn scan_project(project_root: &Path, config: &ProjectConfig) -> io::Result<Self> {
        let canonical_project_root = fs::canonicalize(project_root)?;
        let mut files = Vec::new();

        for input_root in &config.input_roots {
            let root = canonical_project_root.join(input_root);

            if !root.exists() {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("input root does not exist: {}", root.display()),
                ));
            }

            ProjectFile::collect_files(&canonical_project_root, &root, config, &mut files)?;
        }

        for build_file in &config.build_files {
            let path = canonical_project_root.join(build_file);

            if path.is_file() {
                files.push(ProjectFile::read_file(&canonical_project_root, &path)?);
            }
        }

        files.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));

        Ok(Self {
            project_root: canonical_project_root,
            files,
        })
    }
}
