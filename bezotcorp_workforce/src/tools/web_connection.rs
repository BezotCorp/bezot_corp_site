use std::env;
use std::io;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};

use url::Url;

use crate::tools::WebClient;

pub(crate) enum WebConnection {
    ExplicitlyAllowed,
    PublicIp,
    Resolved { host: String, address: SocketAddr },
}

impl WebConnection {
    pub(crate) fn open(url: &Url) -> io::Result<Self> {
        if !matches!(url.scheme(), "http" | "https")
            || url.username() != ""
            || url.password().is_some()
        {
            return Err(Self::denied("Web URL is not allowed"));
        }

        let host = url
            .host_str()
            .ok_or_else(|| Self::denied("Web URL has no host"))?;

        if Self::is_explicitly_allowed(host) {
            return Ok(Self::ExplicitlyAllowed);
        }

        let port = url
            .port_or_known_default()
            .ok_or_else(|| Self::denied("Web URL has no usable port"))?;

        let addresses = (host, port)
            .to_socket_addrs()
            .map_err(io::Error::other)?
            .collect::<Vec<_>>();

        if addresses.is_empty()
            || addresses
                .iter()
                .any(|address| !Self::is_public(address.ip()))
        {
            return Err(Self::denied("Web URL resolves to a non-public address"));
        }

        if host.parse::<IpAddr>().is_ok() {
            return Ok(Self::PublicIp);
        }

        let address = addresses
            .into_iter()
            .next()
            .ok_or_else(|| Self::denied("Web URL has no resolved address"))?;

        Ok(Self::Resolved {
            host: host.to_string(),
            address,
        })
    }

    pub(crate) fn client(self) -> io::Result<WebClient> {
        match self {
            Self::ExplicitlyAllowed => WebClient::shared(),
            Self::PublicIp => WebClient::direct(),
            Self::Resolved { host, address } => WebClient::resolved(&host, address),
        }
    }

    fn denied(message: &str) -> io::Error {
        io::Error::new(io::ErrorKind::PermissionDenied, message)
    }

    fn is_explicitly_allowed(host: &str) -> bool {
        env::var("BEZOTCORP_WEB_ALLOW_HOSTS")
            .ok()
            .into_iter()
            .flat_map(|value| {
                value
                    .split(',')
                    .map(str::trim)
                    .filter(|entry| !entry.is_empty())
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .any(|entry| entry.eq_ignore_ascii_case(host))
    }

    fn is_public(ip: IpAddr) -> bool {
        match ip {
            IpAddr::V4(ip) => {
                !(ip.is_private()
                    || ip.is_loopback()
                    || ip.is_link_local()
                    || ip.is_broadcast()
                    || ip.is_multicast()
                    || ip.is_unspecified()
                    || ip.is_documentation())
            }

            IpAddr::V6(ip) => {
                !(ip.is_loopback()
                    || ip.is_unspecified()
                    || ip.is_multicast()
                    || ip.is_unique_local()
                    || ip.is_unicast_link_local())
            }
        }
    }
}
