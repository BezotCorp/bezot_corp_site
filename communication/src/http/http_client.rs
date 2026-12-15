use std::net::SocketAddr;
use std::time::Duration;

use reqwest::{
    Client,
    header::HeaderMap,
    redirect::Policy,
};
use serde::Serialize;

use crate::{Error, HttpResponse, Result};

#[derive(Clone)]
pub struct HttpClient {
    client: Client,
    maximum_response_bytes: usize,
}

impl HttpClient {
    /// Creates a client that honors the proxy settings of the environment.
    pub fn new(
        user_agent: &str,
        connect_timeout: Duration,
        request_timeout: Duration,
        maximum_response_bytes: usize,
    ) -> Result<Self> {
        Self::build(
            user_agent,
            connect_timeout,
            request_timeout,
            maximum_response_bytes,
            true,
        )
    }

    /// Creates a client whose hostname is bound to an already
    /// validated socket address. Proxies are disabled so that the
    /// validated destination is also the destination actually used.
    pub fn resolved(
        user_agent: &str,
        connect_timeout: Duration,
        request_timeout: Duration,
        maximum_response_bytes: usize,
        host: &str,
        address: SocketAddr,
    ) -> Result<Self> {
        if connect_timeout.is_zero()
            || request_timeout.is_zero()
            || maximum_response_bytes == 0
            || host.trim().is_empty()
        {
            return Err(Error::InvalidConfiguration(
                "resolved HTTP client configuration is invalid",
            ));
        }

        let client = Client::builder()
            .user_agent(user_agent)
            .connect_timeout(connect_timeout)
            .timeout(request_timeout)
            .redirect(Policy::none())
            .no_proxy()
            .resolve(host, address)
            .build()?;

        Ok(Self {
            client,
            maximum_response_bytes,
        })
    }

    /// Creates a client that never uses a proxy, for services running
    /// on the same machine.
    pub fn direct(
        user_agent: &str,
        connect_timeout: Duration,
        request_timeout: Duration,
        maximum_response_bytes: usize,
    ) -> Result<Self> {
        Self::build(
            user_agent,
            connect_timeout,
            request_timeout,
            maximum_response_bytes,
            false,
        )
    }

    fn build(
        user_agent: &str,
        connect_timeout: Duration,
        request_timeout: Duration,
        maximum_response_bytes: usize,
        use_proxy: bool,
    ) -> Result<Self> {
        if connect_timeout.is_zero()
            || request_timeout.is_zero()
            || maximum_response_bytes == 0
        {
            return Err(Error::InvalidConfiguration(
                "HTTP timeouts and response limit must be positive",
            ));
        }

        let mut builder = Client::builder()
            .user_agent(user_agent)
            .connect_timeout(connect_timeout)
            .timeout(request_timeout)
            .redirect(Policy::none());

        if !use_proxy {
            builder = builder.no_proxy();
        }

        let client = builder.build()?;

        Ok(Self {
            client,
            maximum_response_bytes,
        })
    }

    pub async fn get(
        &self,
        url: &str,
        headers: HeaderMap,
    ) -> Result<HttpResponse> {
        let response = self.client.get(url).headers(headers).send().await?;

        HttpResponse::read(response, self.maximum_response_bytes).await
    }

    pub async fn post_json<T: Serialize + ?Sized>(
        &self,
        url: &str,
        headers: HeaderMap,
        body: &T,
    ) -> Result<HttpResponse> {
        let response = self
            .client
            .post(url)
            .headers(headers)
            .json(body)
            .send()
            .await?;

        HttpResponse::read(response, self.maximum_response_bytes).await
    }
}
