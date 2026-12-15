use std::env;
use std::io;
use std::net::{IpAddr, ToSocketAddrs};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use bezotcorp_site_communication::{
    HeaderMap, HeaderName, HeaderValue, HttpClient, block_on,
};
use serde_json::{Value, json};
use url::Url;

use crate::tools::search_provider::SearchProvider;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const MAXIMUM_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const MAXIMUM_PAGE_CONTEXT_BYTES: usize = 64 * 1024;
const MAXIMUM_RESULTS: usize = 8;

static CLIENT: Mutex<Option<HttpClient>> = Mutex::new(None);

pub(crate) fn search_web(query: &str) -> io::Result<Value> {
    let query = query.trim();

    if query.is_empty() || query.len() > 1024 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid web search query",
        ));
    }

    match SearchProvider::configured()? {
        SearchProvider::Searxng => search_searxng(query),
        SearchProvider::Brave => search_brave(query),
    }
}

pub(crate) fn read_web_page(value: &str) -> io::Result<Value> {
    let url = Url::parse(value.trim()).map_err(io::Error::other)?;
    validate_public_url(&url)?;

    let response = block_on(async {
        client()?
            .get(url.as_str(), HeaderMap::new())
            .await?
            .require_success()?
            .into_text()
    })
    .map_err(io::Error::from)?;

    let content = truncate_utf8(&response, MAXIMUM_PAGE_CONTEXT_BYTES);

    Ok(json!({
        "url": url.as_str(),
        "content": content,
        "truncated": content.len() < response.len(),
        "original_bytes": response.len(),
    }))
}

fn search_searxng(query: &str) -> io::Result<Value> {
    let endpoint = env::var("BEZOTCORP_SEARCH_URL").map_err(|_| {
        io::Error::other(
            "BEZOTCORP_SEARCH_URL must reference a SearXNG instance",
        )
    })?;

    let mut url = Url::parse(&endpoint).map_err(io::Error::other)?;

    if !matches!(url.scheme(), "http" | "https") {
        return Err(io::Error::other("Invalid search provider URL"));
    }

    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("q", query);
        pairs.append_pair("format", "json");
    }

    let response = get_json(&url, HeaderMap::new())?;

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
        .unwrap_or_else(|_| {
            "https://api.search.brave.com/res/v1/web/search".to_string()
        });

    let mut url = Url::parse(&endpoint).map_err(io::Error::other)?;

    if url.scheme() != "https" {
        return Err(io::Error::other(
            "Brave Search endpoint must use HTTPS",
        ));
    }

    url.query_pairs_mut()
        .append_pair("q", query)
        .append_pair("count", &MAXIMUM_RESULTS.to_string());

    let variable = env::var("BEZOTCORP_SEARCH_TOKEN_ENV")
        .unwrap_or_else(|_| "BRAVE_SEARCH_API_KEY".to_string());

    let token = env::var(&variable).map_err(|_| {
        io::Error::other(format!(
            "Missing Brave Search token in {variable}",
        ))
    })?;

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

    let response = get_json(&url, headers)?;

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

fn get_json(url: &Url, headers: HeaderMap) -> io::Result<Value> {
    block_on(async {
        client()?
            .get(url.as_str(), headers)
            .await?
            .require_success()?
            .into_json()
    })
    .map_err(io::Error::from)
}

fn client() -> io::Result<HttpClient> {
    let mut slot = CLIENT.lock().unwrap_or_else(PoisonError::into_inner);

    if let Some(client) = slot.as_ref() {
        return Ok(client.clone());
    }

    let client = HttpClient::new(
        "bezotcorp_workforce",
        CONNECT_TIMEOUT,
        REQUEST_TIMEOUT,
        MAXIMUM_RESPONSE_BYTES,
    ).map_err(io::Error::other)?;

    *slot = Some(client.clone());
    Ok(client)
}

fn validate_public_url(url: &Url) -> io::Result<()> {
    if !matches!(url.scheme(), "http" | "https")
        || url.username() != ""
        || url.password().is_some()
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Web URL is not allowed",
        ));
    }

    let host = url.host_str().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Web URL has no host",
        )
    })?;

    if explicitly_allowed(host) {
        return Ok(());
    }

    let port = url.port_or_known_default().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Web URL has no usable port",
        )
    })?;

    let addresses = (host, port)
        .to_socket_addrs()
        .map_err(io::Error::other)?
        .collect::<Vec<_>>();

    if addresses.is_empty()
        || addresses.iter().any(|address| !public_ip(address.ip()))
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Web URL resolves to a non-public address",
        ));
    }

    Ok(())
}

fn explicitly_allowed(host: &str) -> bool {
    env::var("BEZOTCORP_WEB_ALLOW_HOSTS")
        .ok()
        .into_iter()
        .flat_map(|value| {
            value.split(',')
                .map(str::trim)
                .filter(|entry| !entry.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .any(|entry| entry.eq_ignore_ascii_case(host))
}

fn public_ip(ip: IpAddr) -> bool {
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

fn truncate_utf8(value: &str, maximum: usize) -> &str {
    if value.len() <= maximum {
        return value;
    }

    let mut end = maximum;

    while !value.is_char_boundary(end) {
        end -= 1;
    }

    &value[..end]
}
