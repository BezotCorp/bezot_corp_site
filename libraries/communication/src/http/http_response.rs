use reqwest::{Response, StatusCode};
use serde::de::DeserializeOwned;

use crate::{Error, Result};

#[derive(Debug)]
pub struct HttpResponse {
    status: StatusCode,
    body: Vec<u8>,
}

impl HttpResponse {
    pub(crate) async fn read(
        mut response: Response,
        limit: usize,
    ) -> Result<Self> {
        if response
            .content_length()
            .is_some_and(|length| length > limit as u64)
        {
            return Err(Error::MessageTooLarge(limit));
        }

        let status = response.status();
        let mut body = Vec::new();

        while let Some(chunk) = response.chunk().await? {
            if chunk.len() > limit.saturating_sub(body.len()) {
                return Err(Error::MessageTooLarge(limit));
            }

            body.extend_from_slice(&chunk);
        }

        Ok(Self { status, body })
    }

    pub fn status(&self) -> u16 {
        self.status.as_u16()
    }

    pub fn is_success(&self) -> bool {
        self.status.is_success()
    }

    pub fn require_success(self) -> Result<Self> {
        if self.is_success() {
            Ok(self)
        } else {
            Err(Error::HttpStatus(self.status()))
        }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.body
    }

    pub fn into_text(self) -> Result<String> {
        String::from_utf8(self.body).map_err(|error| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, error).into()
        })
    }

    pub fn into_json<T: DeserializeOwned>(self) -> Result<T> {
        Ok(serde_json::from_slice(&self.body)?)
    }
}
