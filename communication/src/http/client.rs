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
    pub fn new(
        user_agent: &str,
        connect_timeout: Duration,
        request_timeout: Duration,
        maximum_response_bytes: usize,
    ) -> Result<Self> {
        if connect_timeout.is_zero()
            || request_timeout.is_zero()
            || maximum_response_bytes == 0
        {
            return Err(Error::InvalidConfiguration(
                "HTTP timeouts and response limit must be positive",
            ));
        }

        let client = Client::builder()
            .user_agent(user_agent)
            .connect_timeout(connect_timeout)
            .timeout(request_timeout)
            .redirect(Policy::none())
            .build()?;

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
