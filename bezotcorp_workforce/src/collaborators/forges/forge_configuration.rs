use std::io;

use serde::{Deserialize, Serialize};
use url::{Host, Url};

use crate::collaborators::forges::{ForgeAuthentication, ForgeKind};
use crate::invalid_input::invalid_input;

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
            || base_url.query().is_some()
            || base_url.fragment().is_some()
        {
            return Err(invalid_input("Invalid forge base URL"));
        }

        if base_url.scheme() == "http" && !Self::is_loopback(&base_url) {
            return Err(invalid_input("Forge HTTP is allowed only on loopback"));
        }

        authentication.validate_for(kind)?;

        Ok(Self {
            kind,
            base_url,
            authentication,
        })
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

    pub(crate) fn allows_authenticated_git_transport(&self, url: &Url) -> bool {
        url.scheme() == "https" || (url.scheme() == "http" && Self::is_loopback(url))
    }

    pub(crate) fn uses_loopback_http(&self) -> bool {
        self.base_url.scheme() == "http" && Self::is_loopback(&self.base_url)
    }

    fn is_loopback(url: &Url) -> bool {
        match url.host() {
            Some(Host::Domain(host)) => host.eq_ignore_ascii_case("localhost"),
            Some(Host::Ipv4(address)) => address.is_loopback(),
            Some(Host::Ipv6(address)) => address.is_loopback(),
            None => false,
        }
    }
}
