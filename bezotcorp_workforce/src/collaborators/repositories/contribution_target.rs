use std::io;
use std::path::{Path, PathBuf};

use crate::collaborators::forges::ForgeConfiguration;

#[derive(Debug)]
pub(crate) struct ContributionTarget {
    project_root: PathBuf,
    repository_root: PathBuf,
    account: String,
    upstream: String,
    fork: String,
    forge: ForgeConfiguration,
}

impl ContributionTarget {
    pub(crate) fn new(
        project_root: PathBuf,
        repository_root: PathBuf,
        account: String,
        upstream: String,
        fork: String,
        forge: Option<ForgeConfiguration>,
    ) -> io::Result<Self> {
        Ok(Self {
            project_root,
            repository_root,
            account,
            upstream,
            fork,
            forge: match forge {
                Some(forge) => forge,
                None => ForgeConfiguration::github_default()?,
            },
        })
    }

    pub(crate) fn project_root(&self) -> &Path {
        &self.project_root
    }

    pub(crate) fn repository_root(&self) -> &Path {
        &self.repository_root
    }

    pub(crate) fn account(&self) -> &str {
        &self.account
    }

    pub(crate) fn upstream(&self) -> &str {
        &self.upstream
    }

    pub(crate) fn fork(&self) -> &str {
        &self.fork
    }

    pub(crate) fn forge(&self) -> &ForgeConfiguration {
        &self.forge
    }
}
