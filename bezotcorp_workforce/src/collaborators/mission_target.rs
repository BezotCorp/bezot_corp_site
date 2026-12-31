use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::collaborators::{ContributionTarget, ForgeKind};

/// Non-secret destination recorded before a mission touches the repository.
#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct MissionTarget {
    repository_root: PathBuf,
    project_root: PathBuf,
    upstream: String,
    fork: String,
    account: String,
    forge_kind: ForgeKind,
    forge_url: String,
}

impl MissionTarget {
    pub(crate) fn from_target(target: &ContributionTarget) -> Self {
        Self {
            repository_root: target.repository_root().to_path_buf(),
            project_root: target.project_root().to_path_buf(),
            upstream: target.upstream().to_string(),
            fork: target.fork().to_string(),
            account: target.account().to_string(),
            forge_kind: target.forge().kind(),
            forge_url: target.forge().base_url().to_string(),
        }
    }
}
