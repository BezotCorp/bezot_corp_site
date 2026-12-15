use std::{io, time::Duration};

use bezotcorp_site_communication::{
    HeaderMap, HeaderName, HeaderValue, HttpClient, block_on,
};
use serde_json::Value;
use url::Url;

use crate::collaborators::forges::ForgeConfiguration;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
const MAXIMUM_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone)]
pub(crate) struct ForgeHttp {
    configuration: ForgeConfiguration,
}

impl ForgeHttp {
    pub(crate) fn new(configuration: ForgeConfiguration) -> Self {
        Self { configuration }
    }

    pub(crate) fn api_url(&self, path: &str) -> io::Result<Url> {
        self.configuration
            .kind()
            .api_url(self.configuration.base_url(), path)
    }

    pub(crate) fn get_json(
        &self,
        url: &Url,
        authorization: &str,
    ) -> io::Result<Value> {
        let headers = self.headers(authorization)?;
        let client = self.client()?;

        block_on(async {
            client
                .get(url.as_str(), headers)
                .await?
                .require_success()?
                .into_json()
        })
        .map_err(io::Error::from)
    }

    pub(crate) fn post_json(
        &self,
        url: &Url,
        authorization: &str,
        body: &Value,
    ) -> io::Result<Value> {
        let headers = self.headers(authorization)?;
        let client = self.client()?;

        block_on(async {
            client
                .post_json(url.as_str(), headers, body)
                .await?
                .require_success()?
                .into_json()
        })
        .map_err(io::Error::from)
    }

    fn headers(&self, authorization: &str) -> io::Result<HeaderMap> {
        let mut headers = HeaderMap::new();

        headers.insert(
            HeaderName::from_static("authorization"),
            HeaderValue::from_str(authorization).map_err(io::Error::other)?,
        );

        headers.insert(
            HeaderName::from_static("accept"),
            HeaderValue::from_static("application/json"),
        );

        if self.configuration.kind().sends_api_version() {
            headers.insert(
                HeaderName::from_static("x-github-api-version"),
                HeaderValue::from_static("2022-11-28"),
            );
        }

        Ok(headers)
    }

    fn client(&self) -> io::Result<HttpClient> {
        let client = if self.configuration.uses_loopback_http() {
            HttpClient::direct(
                "bezotcorp_workforce",
                CONNECT_TIMEOUT,
                REQUEST_TIMEOUT,
                MAXIMUM_RESPONSE_BYTES,
            )
        } else {
            HttpClient::new(
                "bezotcorp_workforce",
                CONNECT_TIMEOUT,
                REQUEST_TIMEOUT,
                MAXIMUM_RESPONSE_BYTES,
            )
        };

        client.map_err(io::Error::other)
    }
}
