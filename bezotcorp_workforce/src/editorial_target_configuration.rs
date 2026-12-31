use std::{io, path::PathBuf};

use serde::Deserialize;

use crate::collaborators::{ContributionTarget, ForgeRegistry};
use crate::invalid_input::invalid_input;

/// Repository selection only. Forge credentials are resolved from the
/// collaborator's professional registry at the beginning of each visit.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EditorialTargetConfiguration {
    project_root: PathBuf,
    repository: PathBuf,
    upstream: String,
    fork: String,
    forge: String,
}

impl EditorialTargetConfiguration {
    pub(crate) fn new(
        project_root: PathBuf,
        repository: PathBuf,
        upstream: String,
        fork: String,
        forge: String,
    ) -> Self {
        Self { project_root, repository, upstream, fork, forge }
    }

    pub(crate) fn resolve(&self, professional: &std::path::Path) -> io::Result<ContributionTarget> {
        if self.upstream.trim().is_empty() || self.fork.trim().is_empty() {
            return Err(invalid_input("Empty editorial repository name"));
        }

        let identity = ForgeRegistry::open(professional)?.get(&self.forge)?;

        Ok(ContributionTarget::new(
            self.project_root.canonicalize()?,
            self.repository.canonicalize()?,
            identity.account().to_string(),
            identity.git_email()?.to_string(),
            identity.git_signing_key_environment()?.to_string(),
            self.upstream.clone(),
            self.fork.clone(),
            identity.configuration().clone(),
        ))
    }
}
