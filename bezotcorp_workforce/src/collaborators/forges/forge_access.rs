use std::{env, io, path::Path};

use crate::collaborators::forges::{
    ForgeAuthentication, ForgeConfiguration, ForgeHttp, ForgeKind, GitHubAppTokenSource, GitHubCli,
};
use crate::invalid_input::invalid_input;

pub(crate) enum ForgeAccess {
    GitHubCli(GitHubCli),
    TokenEnvironment { variable: String },
    GitHubApp(GitHubAppTokenSource),
}

impl ForgeAccess {
    pub(crate) fn open(
        root: &Path,
        configuration: &ForgeConfiguration,
        http: &ForgeHttp,
    ) -> io::Result<Self> {
        match configuration.authentication() {
            ForgeAuthentication::GitHubCli if configuration.kind() == ForgeKind::GitHub => {
                let host = configuration
                    .base_url()
                    .host_str()
                    .ok_or_else(|| io::Error::other("Forge base URL has no host"))?;

                Ok(Self::GitHubCli(GitHubCli::new(root.to_path_buf(), host)))
            }

            ForgeAuthentication::GitHubCli => Err(invalid_input(
                "GitHub CLI authentication is only valid for GitHub",
            )),

            ForgeAuthentication::TokenEnvironment { variable } => Ok(Self::TokenEnvironment {
                variable: variable.clone(),
            }),

            ForgeAuthentication::GitHubApp(credentials) => Ok(Self::GitHubApp(
                GitHubAppTokenSource::new(credentials.clone(), http.clone()),
            )),
        }
    }

    pub(crate) fn github_cli(&self) -> Option<&GitHubCli> {
        match self {
            Self::GitHubCli(cli) => Some(cli),
            _ => None,
        }
    }

    pub(crate) fn token(&self) -> io::Result<String> {
        match self {
            Self::GitHubCli(cli) => cli.token(),

            Self::TokenEnvironment { variable } => {
                let token = env::var(variable).map_err(|_| {
                    io::Error::other(format!(
                        "Missing forge token in environment variable {variable}",
                    ))
                })?;

                if token.trim().is_empty() {
                    return Err(io::Error::other("Empty forge authentication token"));
                }

                Ok(token.trim().to_string())
            }

            Self::GitHubApp(source) => source.token(),
        }
    }

    pub(crate) fn authorization(&self, kind: ForgeKind) -> io::Result<String> {
        Ok(format!("{} {}", kind.authorization_scheme(), self.token()?))
    }

    pub(crate) fn git_username<'a>(&self, account: &'a str) -> &'a str {
        match self {
            Self::GitHubApp(_) => "x-access-token",
            Self::GitHubCli(_) | Self::TokenEnvironment { .. } => account,
        }
    }

    pub(crate) fn authenticated_account(
        &self,
        http: &ForgeHttp,
        kind: ForgeKind,
    ) -> io::Result<String> {
        match self {
            Self::GitHubCli(cli) => cli.authenticated_account(),

            Self::TokenEnvironment { .. } => {
                let response = http.get_json(&http.api_url("user")?, &self.authorization(kind)?)?;

                response["login"]
                    .as_str()
                    .or_else(|| response["username"].as_str())
                    .map(str::to_string)
                    .ok_or_else(|| io::Error::other("Missing forge account login"))
            }

            Self::GitHubApp(source) => source.installation_account(),
        }
    }
}
