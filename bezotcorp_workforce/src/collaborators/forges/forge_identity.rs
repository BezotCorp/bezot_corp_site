use std::io;

use serde::{Deserialize, Serialize};

use crate::collaborators::forges::ForgeConfiguration;
use crate::invalid_input::invalid_input;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct ForgeIdentity {
    account: String,
    #[serde(default)]
    git_email: String,
    #[serde(default)]
    git_signing_key_environment: String,
    configuration: ForgeConfiguration,
}

impl ForgeIdentity {
    pub(crate) fn new(
        account: &str,
        git_email: &str,
        git_signing_key_environment: &str,
        configuration: ForgeConfiguration,
    ) -> io::Result<Self> {
        let account = account.trim();
        let git_email = git_email.trim();
        let git_signing_key_environment = git_signing_key_environment.trim();

        if account.is_empty() || account.len() > 128 {
            return Err(invalid_input("Invalid forge account"));
        }

        if git_email.is_empty()
            || git_email.len() > 320
            || git_email.contains(['\n', '\r'])
            || !git_email.contains('@')
        {
            return Err(invalid_input("Invalid collaborator Git email"));
        }

        if git_signing_key_environment.is_empty()
            || git_signing_key_environment.contains(['\n', '\r', '='])
        {
            return Err(invalid_input(
                "Invalid Git signing key environment variable",
            ));
        }

        Ok(Self {
            account: account.to_string(),
            git_email: git_email.to_string(),
            git_signing_key_environment: git_signing_key_environment.to_string(),
            configuration,
        })
    }

    pub(crate) fn account(&self) -> &str {
        &self.account
    }

    pub(crate) fn git_email(&self) -> io::Result<&str> {
        if self.git_email.trim().is_empty() {
            return Err(io::Error::other(
                "Forge identity must be reconfigured with a Git email",
            ));
        }

        Ok(&self.git_email)
    }

    pub(crate) fn git_signing_key_environment(&self) -> io::Result<&str> {
        if self.git_signing_key_environment.trim().is_empty() {
            return Err(io::Error::other(
                "Forge identity must be reconfigured with a Git signing key",
            ));
        }

        Ok(&self.git_signing_key_environment)
    }

    pub(crate) fn configuration(&self) -> &ForgeConfiguration {
        &self.configuration
    }
}
