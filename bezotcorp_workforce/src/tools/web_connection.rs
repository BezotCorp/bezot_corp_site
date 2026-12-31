use std::env;
use std::io;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};

use url::{Host, Url};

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

        match url.host() {
            Some(Host::Ipv4(ip)) => {
                return Self::public_literal(IpAddr::V4(ip));
            }
            Some(Host::Ipv6(ip)) => {
                return Self::public_literal(IpAddr::V6(ip));
            }
            Some(Host::Domain(_)) => {}
            None => return Err(Self::denied("Web URL has no host")),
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

    fn public_literal(ip: IpAddr) -> io::Result<Self> {
        if Self::is_public(ip) {
            Ok(Self::PublicIp)
        } else {
            Err(Self::denied("Web URL uses a non-public address"))
        }
    }

    fn is_public(ip: IpAddr) -> bool {
        match ip {
            IpAddr::V4(ip) => {
                let [first, second, third, _] = ip.octets();

                !(first == 0
                    || first >= 240
                    || (first == 100 && (64..=127).contains(&second))
                    || (first == 192 && second == 0 && third == 0)
                    || (first == 192 && second == 88 && third == 99)
                    || (first == 198 && matches!(second, 18 | 19))
                    || ip.is_private()
                    || ip.is_loopback()
                    || ip.is_link_local()
                    || ip.is_broadcast()
                    || ip.is_multicast()
                    || ip.is_unspecified()
                    || ip.is_documentation())
            }

            IpAddr::V6(ip) => {
                if let Some(mapped) = ip.to_ipv4_mapped() {
                    return Self::is_public(IpAddr::V4(mapped));
                }

                let segments = ip.segments();

                // Exclude special-purpose and transition ranges, not just local addresses.
                segments[0] & 0xe000 == 0x2000
                    && !(segments[0] == 0x2001 && segments[1] < 0x0200)
                    && !(segments[0] == 0x2001 && segments[1] == 0x0db8)
                    && segments[0] != 0x2002
                    && !(segments[0] == 0x3fff && segments[1] < 0x1000)
            }
        }
    }
}
