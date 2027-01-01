use std::env;
use std::io;

use bezotcorp_site_communication::{HeaderMap, HeaderName, HeaderValue};
use serde_json::{Value, json};
use url::Url;

use crate::invalid_input::invalid_input;
use crate::tools::WebClient;

const MAXIMUM_RESULTS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SearchProvider {
    Searxng,
    Brave,
}

impl SearchProvider {
    pub(crate) fn parse(value: &str) -> io::Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "searxng" => Ok(Self::Searxng),
            "brave" => Ok(Self::Brave),
            value => Err(invalid_input(format!(
                "Unsupported search provider: {value}"
            ))),
        }
    }

    pub(crate) fn configured() -> io::Result<Self> {
        Self::parse(
            &env::var("BEZOTCORP_SEARCH_PROVIDER").unwrap_or_else(|_| "searxng".to_string()),
        )
    }

    pub(crate) fn search(self, query: &str) -> io::Result<Value> {
        match self {
            Self::Searxng => Self::search_searxng(query),
            Self::Brave => Self::search_brave(query),
        }
    }

    fn search_searxng(query: &str) -> io::Result<Value> {
        let endpoint = env::var("BEZOTCORP_SEARCH_URL").map_err(|_| {
            io::Error::other("BEZOTCORP_SEARCH_URL must reference a SearXNG instance")
        })?;

        let mut url = Url::parse(&endpoint).map_err(io::Error::other)?;

        if !matches!(url.scheme(), "http" | "https") || !Self::valid_endpoint(&url) {
            return Err(io::Error::other("Invalid search provider URL"));
        }

        Self::remove_parameters(&mut url, &["q", "format"]);
        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("q", query);
            pairs.append_pair("format", "json");
        }

        let response = WebClient::shared()?.get_json(&url, HeaderMap::new())?;

        let results = response["results"]
            .as_array()
            .into_iter()
            .flatten()
            .take(MAXIMUM_RESULTS)
            .filter_map(|entry| {
                Some(json!({
                    "title": entry["title"].as_str().unwrap_or(""),
                    "url": entry["url"].as_str()?,
                    "summary": entry["content"].as_str().unwrap_or(""),
                    "provider": "searxng",
                    "engine": entry["engine"],
                }))
            })
            .collect::<Vec<_>>();

        Ok(json!({
            "query": query,
            "provider": "searxng",
            "results": results,
        }))
    }

    fn search_brave(query: &str) -> io::Result<Value> {
        let endpoint = env::var("BEZOTCORP_SEARCH_URL")
            .unwrap_or_else(|_| "https://api.search.brave.com/res/v1/web/search".to_string());

        let mut url = Url::parse(&endpoint).map_err(io::Error::other)?;

        if url.scheme() != "https" || !Self::valid_endpoint(&url) {
            return Err(io::Error::other("Brave Search endpoint must use HTTPS"));
        }

        Self::remove_parameters(&mut url, &["q", "count"]);
        url.query_pairs_mut()
            .append_pair("q", query)
            .append_pair("count", &MAXIMUM_RESULTS.to_string());

        let variable = env::var("BEZOTCORP_SEARCH_TOKEN_ENV")
            .unwrap_or_else(|_| "BRAVE_SEARCH_API_KEY".to_string());

        let token = env::var(&variable)
            .map_err(|_| io::Error::other(format!("Missing Brave Search token in {variable}")))?;

        if token.trim().is_empty() {
            return Err(io::Error::other("Empty Brave Search token"));
        }

        let mut headers = HeaderMap::new();
        headers.insert(
            HeaderName::from_static("x-subscription-token"),
            HeaderValue::from_str(token.trim()).map_err(io::Error::other)?,
        );
        headers.insert(
            HeaderName::from_static("accept"),
            HeaderValue::from_static("application/json"),
        );

        let response = WebClient::shared()?
            .get_json(&url, headers)
            .map_err(|error| io::Error::new(error.kind(), "Brave Search request failed"))?;

        let results = response["web"]["results"]
            .as_array()
            .into_iter()
            .flatten()
            .take(MAXIMUM_RESULTS)
            .filter_map(|entry| {
                Some(json!({
                    "title": entry["title"].as_str().unwrap_or(""),
                    "url": entry["url"].as_str()?,
                    "summary": entry["description"].as_str().unwrap_or(""),
                    "provider": "brave",
                }))
            })
            .collect::<Vec<_>>();

        Ok(json!({
            "query": query,
            "provider": "brave",
            "results": results,
        }))
    }

    fn valid_endpoint(url: &Url) -> bool {
        url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none()
    }

    fn remove_parameters(url: &mut Url, reserved: &[&str]) {
        let pairs = url
            .query_pairs()
            .filter(|(key, _)| !reserved.contains(&key.as_ref()))
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect::<Vec<_>>();

        url.set_query(None);
        if !pairs.is_empty() {
            url.query_pairs_mut().extend_pairs(pairs);
        }
    }
}
