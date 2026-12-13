use serde::{Deserialize, Serialize};

/// One released version of a tool, as listed in its `CHANGELOG.md`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ChangelogRelease {
    pub(crate) version: String,
    pub(crate) date: String,
    pub(crate) sections: Vec<ChangelogSection>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ChangelogSection {
    pub(crate) title: String,
    pub(crate) items: Vec<ChangelogItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ChangelogItem {
    pub(crate) text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) hash: Option<String>,
}
