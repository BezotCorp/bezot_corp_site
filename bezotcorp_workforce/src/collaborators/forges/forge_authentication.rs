use std::io;

use serde::{Deserialize, Serialize};

use crate::collaborators::forges::{ForgeKind, GitHubAppCredentials};
use crate::invalid_input::invalid_input;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "type")]
pub(crate) enum ForgeAuthentication {
    #[serde(rename = "github_cli")]
    GitHubCli,
    #[serde(rename = "token_environment")]
    TokenEnvironment { variable: String },
    #[serde(rename = "github_app")]
    GitHubApp(GitHubAppCredentials),
}

impl ForgeAuthentication {
    pub(crate) fn is_github_cli(&self) -> bool {
        matches!(self, Self::GitHubCli)
    }

    pub(crate) fn validate_for(&self, kind: ForgeKind) -> io::Result<()> {
        if kind == ForgeKind::Gitea && !matches!(self, Self::TokenEnvironment { .. }) {
            return Err(invalid_input("Gitea requires token authentication"));
        }

        if !kind.supports_github_app() && matches!(self, Self::GitHubApp(_)) {
            return Err(invalid_input(
                "GitHub App authentication is only valid for GitHub",
            ));
        }

        match self {
            Self::GitHubCli => {}
            Self::TokenEnvironment { variable } => {
                if variable.trim().is_empty() {
                    return Err(invalid_input("Empty forge token environment variable"));
                }
            }
            Self::GitHubApp(credentials) => {
                if !credentials.is_complete() {
                    return Err(invalid_input("Invalid GitHub App configuration"));
                }
            }
        }

        Ok(())
    }
}
