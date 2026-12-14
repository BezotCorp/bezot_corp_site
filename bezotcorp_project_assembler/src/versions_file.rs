use std::{collections::BTreeMap, io, path::Path};

use bezotcorp_site_filesystem::{JsonIndentation, WriteOutcome, open_file_location, Json};
use serde::{Deserialize, Serialize};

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
        open_file_location(path)
            .and_then(|(directory, name)| Json::read(&directory, &name))
            .unwrap_or_default()
    }

    /// Writes the file only when its content really changes. Returns whether
    /// it was written.
    pub(crate) fn write_if_changed(&self, path: &Path) -> io::Result<bool> {
        let (directory, name) = open_file_location(path)?;
        let outcome = Json::write_indented(&directory, &name, self, JsonIndentation::Tab)?;

        Ok(outcome == WriteOutcome::Written)
    }
}
