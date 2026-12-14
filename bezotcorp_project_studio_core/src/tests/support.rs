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
    let source = std::fs::read_to_string(path)?;

    serde_json::from_str(&source).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}
