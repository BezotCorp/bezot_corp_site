use std::io;

use serde_json::Value;

use crate::invalid_input::invalid_input;
use crate::tools::SearchProvider;

pub(crate) struct WebQuery<'a> {
    text: &'a str,
}

impl<'a> WebQuery<'a> {
    pub(crate) fn parse(text: &'a str) -> io::Result<Self> {
        let text = text.trim();

        if text.is_empty() || text.len() > 1024 {
            return Err(invalid_input("Invalid web search query"));
        }

        Ok(Self { text })
    }

    pub(crate) fn search(&self) -> io::Result<Value> {
        SearchProvider::configured()?.search(self.text)
    }
}
