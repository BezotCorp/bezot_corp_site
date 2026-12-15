use std::path::{Path, PathBuf};

use crate::collaborators::ForgeConfiguration;

#[derive(Debug)]
pub(crate) struct ContributionTarget {
    project_root: PathBuf,
    repository_root: PathBuf,
    account: String,
    git_email: String,
    git_signing_key_environment: String,
    upstream: String,
    fork: String,
    forge: ForgeConfiguration,
}

impl ContributionTarget {
    pub(crate) fn new(
        project_root: PathBuf,
        repository_root: PathBuf,
        account: String,
        git_email: String,
        git_signing_key_environment: String,
        upstream: String,
        fork: String,
        forge: ForgeConfiguration,
    ) -> Self {
        Self {
            project_root,
            repository_root,
            account,
            git_email,
            git_signing_key_environment,
            upstream,
            fork,
            forge,
        }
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

    pub(crate) fn git_email(&self) -> &str {
        &self.git_email
    }

    pub(crate) fn git_signing_key_environment(&self) -> &str {
        &self.git_signing_key_environment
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
