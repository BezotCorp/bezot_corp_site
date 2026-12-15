use std::io;

use serde_json::{json, Value};
use url::Url;

use crate::tools::WebConnection;

const MAXIMUM_CONTEXT_BYTES: usize = 64 * 1024;

pub(crate) struct WebPage {
    url: Url,
    text: String,
}

impl WebPage {
    pub(crate) fn read(value: &str) -> io::Result<Self> {
        let url = Url::parse(value.trim()).map_err(io::Error::other)?;

        let client = WebConnection::open(&url)?.client()?;
        let text = client.get_text(&url)?;

        Ok(Self { url, text })
    }

    pub(crate) fn to_value(&self) -> Value {
        let content = Self::truncate(&self.text, MAXIMUM_CONTEXT_BYTES);

        json!({
            "url": self.url.as_str(),
            "content": content,
            "truncated": content.len() < self.text.len(),
            "original_bytes": self.text.len(),
        })
    }

    fn truncate(value: &str, maximum: usize) -> &str {
        if value.len() <= maximum {
            return value;
        }

        let mut end = maximum;

        while !value.is_char_boundary(end) {
            end -= 1;
        }

        &value[..end]
    }
}
