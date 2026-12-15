use std::io;

use serde::{Deserialize, Serialize};
use url::Url;

use crate::collaborators::forges::{
    ForgeAuthentication, ForgeKind,
};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct ForgeConfiguration {
    kind: ForgeKind,
    base_url: Url,
    authentication: ForgeAuthentication,
}

impl ForgeConfiguration {
    pub(crate) fn new(
        kind: ForgeKind,
        base_url: &str,
        authentication: ForgeAuthentication,
    ) -> io::Result<Self> {
        let base_url = Url::parse(base_url).map_err(io::Error::other)?;

        if !matches!(base_url.scheme(), "http" | "https")
            || base_url.host_str().is_none()
            || base_url.username() != ""
            || base_url.password().is_some()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid forge base URL",
            ));
        }

        if kind == ForgeKind::Gitea
            && !matches!(
                &authentication,
                ForgeAuthentication::TokenEnvironment { .. }
            )
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Gitea requires token authentication",
            ));
        }

        if kind != ForgeKind::GitHub
            && matches!(&authentication, ForgeAuthentication::GitHubApp { .. })
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "GitHub App authentication is only valid for GitHub",
            ));
        }

        match &authentication {
            ForgeAuthentication::GitHubCli => {}
            ForgeAuthentication::TokenEnvironment { variable } => {
                if variable.trim().is_empty() {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "Empty forge token environment variable",
                    ));
                }
            }
            ForgeAuthentication::GitHubApp {
                app_id_environment,
                private_key_environment,
                installation_id,
            } => {
                if app_id_environment.trim().is_empty()
                    || private_key_environment.trim().is_empty()
                    || *installation_id == 0
                {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "Invalid GitHub App configuration",
                    ));
                }
            }
        }

        Ok(Self {
            kind,
            base_url,
            authentication,
        })
    }

    pub(crate) fn github_default() -> io::Result<Self> {
        Self::new(
            ForgeKind::GitHub,
            "https://github.com",
            ForgeAuthentication::GitHubCli,
        )
    }

    pub(crate) fn kind(&self) -> ForgeKind {
        self.kind
    }

    pub(crate) fn base_url(&self) -> &Url {
        &self.base_url
    }

    pub(crate) fn authentication(&self) -> &ForgeAuthentication {
        &self.authentication
    }
}
