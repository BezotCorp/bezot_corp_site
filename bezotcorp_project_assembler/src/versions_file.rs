use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::Path,
};

use bezotcorp_site_common::invalid_data;
use serde::{Deserialize, Serialize};
use serde_json::ser::{PrettyFormatter, Serializer};

use crate::changelog_release::ChangelogRelease;

/// What the site shows about one published tool.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ToolVersions {
    pub(crate) repository: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) version: Option<String>,
    #[serde(default)]
    pub(crate) changelog: Vec<ChangelogRelease>,
}

/// `content/versions.json`: the committed, versioned fallback of the latest
/// tool versions. The key order and the indentation are stable, so a refresh
/// that learns nothing new leaves the file byte for byte unchanged.
#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct VersionsFile {
    #[serde(default)]
    pub(crate) tools: BTreeMap<String, ToolVersions>,
}

impl VersionsFile {
    /// A missing or unreadable file is an empty fallback, never an error: the
    /// refresh then simply rebuilds it.
    pub(crate) fn read_or_default(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn to_pretty_json(&self) -> io::Result<String> {
        let mut bytes = Vec::new();
        let formatter = PrettyFormatter::with_indent(b"\t");
        let mut serializer = Serializer::with_formatter(&mut bytes, formatter);

        Serialize::serialize(self, &mut serializer).map_err(invalid_data)?;
        bytes.push(b'\n');

        String::from_utf8(bytes).map_err(invalid_data)
    }

    /// Writes the file only when its content really changes. Returns whether
    /// it was written.
    pub(crate) fn write_if_changed(&self, path: &Path) -> io::Result<bool> {
        let serialized = self.to_pretty_json()?;

        if fs::read_to_string(path).is_ok_and(|existing| existing == serialized) {
            return Ok(false);
        }

        let parent = path
            .parent()
            .ok_or_else(|| invalid_data("versions file has no parent directory"))?;

        let mut temporary = tempfile::NamedTempFile::new_in(parent)?;

        temporary.write_all(serialized.as_bytes())?;
        temporary.as_file().sync_all()?;

        temporary.persist(path).map_err(|error| error.error)?;

        Ok(true)
    }
}
