use std::{
    io,
    sync::{Mutex, PoisonError},
    time::Duration,
};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_communication::{Error, HeaderMap, HttpClient, block_on};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const OLLAMA_GENERATE_ENDPOINT: &str = "http://localhost:11434/api/generate";
const OLLAMA_TAGS_ENDPOINT: &str = "http://localhost:11434/api/tags";

const USER_AGENT: &str = "bezotcorp_project_editorial_ai";
/// Ollama runs on this machine: it answers immediately or not at all.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// A local model may need to be loaded into memory, then generates the whole
/// reply before answering.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15 * 60);
/// A generated draft or review is a few thousand words of JSON.
const MAXIMUM_RESPONSE_BYTES: usize = 8 * 1024 * 1024;

/// One client for the whole process: Ollama is local, so it never goes through
/// a proxy.
static CLIENT: Mutex<Option<HttpClient>> = Mutex::new(None);

fn client() -> io::Result<HttpClient> {
    let mut slot = CLIENT.lock().unwrap_or_else(PoisonError::into_inner);

    if let Some(client) = slot.as_ref() {
        return Ok(client.clone());
    }

    let client = HttpClient::direct(
        USER_AGENT,
        CONNECT_TIMEOUT,
        REQUEST_TIMEOUT,
        MAXIMUM_RESPONSE_BYTES,
    )?;

    *slot = Some(client.clone());

    Ok(client)
}

/// A model already pulled locally (`ollama list`), as reported by Ollama's
/// `/api/tags` endpoint. `size_bytes` is the on-disk size of the quantized
/// weights, which is also the closest available proxy for the VRAM it needs
/// once loaded — good enough to warn a caller before they pick a model that
/// will not fit and swap. `capabilities` and `family` let a caller flag
/// models specialized for code (fill-in-the-middle "insert" capability, or
/// a "coder" name) as a weaker fit for prose generation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct OllamaModel {
    name: String,
    #[serde(default)]
    parameter_size: String,
    #[serde(default)]
    family: String,
    #[serde(default)]
    size_bytes: u64,
    #[serde(default)]
    capabilities: Vec<String>,
}

/// Lists every model already pulled locally. Never contacts a hosted API.
pub(crate) fn list_models() -> io::Result<Vec<OllamaModel>> {
    let client = client()?;
    let body: OllamaTagsResponse = block_on(async {
        client
            .get(OLLAMA_TAGS_ENDPOINT, HeaderMap::new())
            .await?
            .require_success()?
            .into_json()
    })
    .map_err(tags_error)?;

    Ok(body
        .models
        .into_iter()
        .map(|entry| OllamaModel {
            name: entry.name,
            parameter_size: entry
                .details
                .as_ref()
                .map(|details| details.parameter_size.clone())
                .unwrap_or_default(),
            family: entry
                .details
                .map(|details| details.family)
                .unwrap_or_default(),
            size_bytes: entry.size,
            capabilities: entry.capabilities,
        })
        .collect())
}

#[derive(Debug, Deserialize)]
struct OllamaTagsResponse {
    models: Vec<OllamaTagsModel>,
}

#[derive(Debug, Deserialize)]
struct OllamaTagsModel {
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    details: Option<OllamaTagsModelDetails>,
    #[serde(default)]
    capabilities: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct OllamaTagsModelDetails {
    #[serde(default)]
    parameter_size: String,
    #[serde(default)]
    family: String,
}

fn tags_error(error: Error) -> io::Error {
    io::Error::other(format!(
        "could not reach Ollama at {OLLAMA_TAGS_ENDPOINT} (is `ollama serve` running?): {error}"
    ))
}

/// Sends a prompt to a local Ollama server and parses the model's reply as
/// JSON. Ollama's `format: "json"` option guarantees syntactically valid
/// JSON output but not any particular shape, so callers still need to parse
/// the returned `Value` into whatever structure they asked the model for in
/// the prompt.
pub(crate) fn generate_json(model: &str, prompt: &str) -> io::Result<Value> {
    let request_body = json!({
        "model": model,
        "prompt": prompt,
        "format": "json",
        "stream": false,
    });

    let client = client()?;
    let body: OllamaGenerateResponse = block_on(async {
        client
            .post_json(OLLAMA_GENERATE_ENDPOINT, HeaderMap::new(), &request_body)
            .await?
            .require_success()?
            .into_json()
    })
    .map_err(ollama_error)?;

    serde_json::from_str(&body.response).map_err(|error| {
        invalid_data(format!(
            "model \"{model}\" did not return the expected JSON shape: {error} (raw reply: {})",
            body.response
        ))
    })
}

#[derive(Debug, Deserialize)]
struct OllamaGenerateResponse {
    response: String,
}

fn ollama_error(error: Error) -> io::Error {
    io::Error::other(format!(
        "could not reach Ollama at {OLLAMA_GENERATE_ENDPOINT} (is `ollama serve` running and is the model pulled?): {error}"
    ))
}
