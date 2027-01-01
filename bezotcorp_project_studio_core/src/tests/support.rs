use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

pub(crate) fn temporary_project_root(label: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();

    std::env::temp_dir().join(format!(
        "bezotcorp_project_studio_core_{label}_{}_{}",
        std::process::id(),
        stamp
    ))
}

pub(crate) fn read_json(path: &Path) -> io::Result<Value> {
    let (directory, relative) =
        bezotcorp_site_filesystem::open_file_location(path)?;
    let source =
        bezotcorp_site_filesystem::File::read_string(&directory, &relative)?;

    serde_json::from_str(&source).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

pub(crate) fn create_directory(
    path: impl AsRef<Path>,
) -> bezotcorp_site_filesystem::Result<()> {
    bezotcorp_site_filesystem::Directory::create(path)
}

pub(crate) fn write_file(
    path: impl AsRef<Path>,
    contents: impl AsRef<[u8]>,
) -> bezotcorp_site_filesystem::Result<()> {
    let (directory, relative) =
        bezotcorp_site_filesystem::open_file_location(path)?;
    bezotcorp_site_filesystem::File::replace(
        &directory,
        &relative,
        contents.as_ref(),
    )
}

pub(crate) fn read_file(
    path: impl AsRef<Path>,
) -> bezotcorp_site_filesystem::Result<Vec<u8>> {
    let (directory, relative) =
        bezotcorp_site_filesystem::open_file_location(path)?;
    bezotcorp_site_filesystem::File::read(&directory, &relative)
}

pub(crate) fn remove_directory(
    path: impl AsRef<Path>,
) -> bezotcorp_site_filesystem::Result<()> {
    let (directory, relative) =
        bezotcorp_site_filesystem::open_file_location(path)?;
    directory.remove_directory_tree(&relative)
}
