use std::io;

use bezotcorp_site_filesystem::{Directory, File, RelativePath, Sha256Digest};

use crate::project_config::ProjectConfig;

#[derive(Debug)]
pub(crate) struct ProjectFile {
    pub(crate) relative_path: String,
    pub(crate) size: u64,
    pub(crate) hash: String,
}

impl ProjectFile {
    /// Collects the files below `input_root`. A symbolic link or a special
    /// file anywhere in an input root is an error: it could not be tracked
    /// faithfully.
    pub(crate) fn collect_files(
        project: &Directory,
        input_root: &RelativePath,
        config: &ProjectConfig,
        files: &mut Vec<ProjectFile>,
    ) -> io::Result<()> {
        let root = project.open_directory(input_root)?;

        for path in
            root.files(|path| !should_ignore(&slash_path(&input_root.join(path)), config))?
        {
            files.push(Self::read_file(project, &input_root.join(&path))?);
        }

        Ok(())
    }

    pub(crate) fn read_file(project: &Directory, path: &RelativePath) -> io::Result<Self> {
        let bytes = File::read(project, path)?;

        Ok(Self {
            relative_path: slash_path(path),
            size: bytes.len() as u64,
            hash: Sha256Digest::from_bytes(&bytes).to_string(),
        })
    }
}

fn slash_path(path: &RelativePath) -> String {
    path.as_ref().to_string_lossy().replace('\\', "/")
}

fn should_ignore(relative_path: &str, config: &ProjectConfig) -> bool {
    let normalized = if relative_path.ends_with('/') {
        relative_path.to_string()
    } else {
        format!("{relative_path}/")
    };

    config.ignored_paths.iter().any(|ignored| {
        relative_path == ignored.trim_end_matches('/')
            || normalized.starts_with(ignored)
            || relative_path.starts_with(ignored)
    })
}
