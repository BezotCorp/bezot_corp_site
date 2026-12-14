use bezotcorp_site_common::invalid_data;
use std::{io, path::Path, process::Command};

use crate::project_paths::studio_core_executable;
use bezotcorp_site_common::ContentEntry;

pub(crate) fn load_content_entries(project_root: &Path) -> io::Result<Vec<ContentEntry>> {
    let output = Command::new(studio_core_executable())
        .arg(project_root)
        .args(["content", "list", "--format", "json"])
        .output()?;

    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).to_string(),
        ));
    }

    serde_json::from_slice(&output.stdout).map_err(invalid_data)
}
