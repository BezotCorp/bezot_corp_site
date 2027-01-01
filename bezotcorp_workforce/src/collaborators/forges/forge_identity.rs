use std::io;

use serde::{Deserialize, Serialize};

use crate::collaborators::forges::{ForgeConfiguration, RepositoryName};
use crate::invalid_input::invalid_input;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct ForgeIdentity {
    account: String,
    git_email: String,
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

        if account.len() > 128 || RepositoryName::parse(&format!("{account}/repository")).is_err() {
            return Err(invalid_input("Invalid forge account"));
        }

        if git_email.is_empty()
            || git_email.len() > 320
            || git_email.chars().any(char::is_control)
            || !git_email.contains('@')
        {
            return Err(invalid_input("Invalid collaborator Git email"));
        }

        if git_signing_key_environment.is_empty()
            || git_signing_key_environment.contains('=')
            || git_signing_key_environment.chars().any(char::is_control)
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

    pub(crate) fn validate(&self) -> io::Result<()> {
        let configuration = ForgeConfiguration::new(
            self.configuration.kind(),
            self.configuration.base_url().as_str(),
            self.configuration.authentication().clone(),
        )?;
        let validated = Self::new(
            &self.account,
            &self.git_email,
            &self.git_signing_key_environment,
            configuration,
        )?;
        if validated.account != self.account
            || validated.git_email != self.git_email
            || validated.git_signing_key_environment != self.git_signing_key_environment
        {
            return Err(invalid_input("Noncanonical forge identity"));
        }
        Ok(())
    }

    pub(crate) fn account(&self) -> &str {
        &self.account
    }

    pub(crate) fn git_email(&self) -> io::Result<&str> {
        if self.git_email.trim().is_empty() {
            return Err(io::Error::other("Forge identity requires a Git email"));
        }

        Ok(&self.git_email)
    }

    pub(crate) fn git_signing_key_environment(&self) -> io::Result<&str> {
        if self.git_signing_key_environment.trim().is_empty() {
            return Err(io::Error::other(
                "Forge identity requires a Git signing key",
            ));
        }

        Ok(&self.git_signing_key_environment)
    }

    pub(crate) fn configuration(&self) -> &ForgeConfiguration {
        &self.configuration
    }
}
