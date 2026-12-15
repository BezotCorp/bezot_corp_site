use std::io;

use serde::{Deserialize, Serialize};
use url::Url;

use crate::invalid_input::invalid_input;

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) enum ForgeKind {
    #[serde(rename = "github")]
    GitHub,
    #[serde(rename = "gitea")]
    Gitea,
}

impl ForgeKind {
    pub(crate) fn parse(value: &str) -> io::Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "github" => Ok(Self::GitHub),
            "gitea" => Ok(Self::Gitea),
            _ => Err(invalid_input(format!(
                "Unsupported forge provider: {value}"
            ))),
        }
    }

    pub(crate) fn default_base_url(self) -> Option<&'static str> {
        match self {
            Self::GitHub => Some("https://github.com"),
            Self::Gitea => None,
        }
    }

    pub(crate) fn api_url(self, base: &Url, path: &str) -> io::Result<Url> {
        if self == Self::GitHub
            && base
                .host_str()
                .is_some_and(|host| host.eq_ignore_ascii_case("github.com"))
        {
            return Url::parse(&format!("https://api.github.com/{path}")).map_err(io::Error::other);
        }

        let mut url = base.clone();
        let normalized = url.path().trim_end_matches('/');

        url.set_path(&format!("{normalized}/{}/{path}", self.api_prefix()));
        url.set_query(None);
        url.set_fragment(None);

        Ok(url)
    }

    fn api_prefix(self) -> &'static str {
        match self {
            Self::GitHub => "api/v3",
            Self::Gitea => "api/v1",
        }
    }

    pub(crate) fn authorization_scheme(self) -> &'static str {
        match self {
            Self::GitHub => "Bearer",
            Self::Gitea => "token",
        }
    }

    pub(crate) fn sends_api_version(self) -> bool {
        self == Self::GitHub
    }

    pub(crate) fn supports_github_app(self) -> bool {
        self == Self::GitHub
    }
}
