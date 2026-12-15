use std::io;
use std::net::SocketAddr;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use bezotcorp_site_communication::{block_on, HeaderMap, HttpClient};
use serde_json::Value;
use url::Url;

const USER_AGENT: &str = "bezotcorp_workforce";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const MAXIMUM_RESPONSE_BYTES: usize = 2 * 1024 * 1024;

static SHARED: Mutex<Option<HttpClient>> = Mutex::new(None);

pub(crate) struct WebClient {
    client: HttpClient,
}

impl WebClient {
    pub(crate) fn shared() -> io::Result<Self> {
        let mut slot = SHARED.lock().unwrap_or_else(PoisonError::into_inner);

        if let Some(client) = slot.as_ref() {
            return Ok(Self {
                client: client.clone(),
            });
        }

        let client = HttpClient::new(
            USER_AGENT,
            CONNECT_TIMEOUT,
            REQUEST_TIMEOUT,
            MAXIMUM_RESPONSE_BYTES,
        )
        .map_err(io::Error::other)?;

        *slot = Some(client.clone());

        Ok(Self { client })
    }

    pub(crate) fn direct() -> io::Result<Self> {
        let client = HttpClient::direct(
            USER_AGENT,
            CONNECT_TIMEOUT,
            REQUEST_TIMEOUT,
            MAXIMUM_RESPONSE_BYTES,
        )
        .map_err(io::Error::other)?;

        Ok(Self { client })
    }

    pub(crate) fn resolved(host: &str, address: SocketAddr) -> io::Result<Self> {
        let client = HttpClient::resolved(
            USER_AGENT,
            CONNECT_TIMEOUT,
            REQUEST_TIMEOUT,
            MAXIMUM_RESPONSE_BYTES,
            host,
            address,
        )
        .map_err(io::Error::other)?;

        Ok(Self { client })
    }

    pub(crate) fn get_json(&self, url: &Url, headers: HeaderMap) -> io::Result<Value> {
        block_on(async {
            self.client
                .get(url.as_str(), headers)
                .await?
                .require_success()?
                .into_json()
        })
        .map_err(io::Error::from)
    }

    pub(crate) fn get_text(&self, url: &Url) -> io::Result<String> {
        block_on(async {
            self.client
                .get(url.as_str(), HeaderMap::new())
                .await?
                .require_success()?
                .into_text()
        })
        .map_err(io::Error::from)
    }
}
