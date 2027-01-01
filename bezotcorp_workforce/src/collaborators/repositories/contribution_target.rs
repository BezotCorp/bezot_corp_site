use std::{
    io,
    path::{Path, PathBuf},
};

use crate::collaborators::{ForgeConfiguration, ForgeIdentity};

#[derive(Debug)]
pub(crate) struct ContributionTarget {
    project_root: PathBuf,
    repository_root: PathBuf,
    upstream: String,
    fork: String,
    identity: ForgeIdentity,
}

impl ContributionTarget {
    pub(crate) fn new(
        project_root: PathBuf,
        repository_root: PathBuf,
        upstream: String,
        fork: String,
        identity: ForgeIdentity,
    ) -> io::Result<Self> {
        identity.git_email()?;
        identity.git_signing_key_environment()?;

        Ok(Self {
            project_root,
            repository_root,
            upstream,
            fork,
            identity,
        })
    }

    pub(crate) fn project_root(&self) -> &Path {
        &self.project_root
    }

    pub(crate) fn repository_root(&self) -> &Path {
        &self.repository_root
    }

    pub(crate) fn account(&self) -> &str {
        self.identity.account()
    }

    pub(crate) fn git_email(&self) -> io::Result<&str> {
        self.identity.git_email()
    }

    pub(crate) fn git_signing_key_environment(&self) -> io::Result<&str> {
        self.identity.git_signing_key_environment()
    }

    pub(crate) fn upstream(&self) -> &str {
        &self.upstream
    }

    pub(crate) fn fork(&self) -> &str {
        &self.fork
    }

    pub(crate) fn forge(&self) -> &ForgeConfiguration {
        self.identity.configuration()
    }
}
