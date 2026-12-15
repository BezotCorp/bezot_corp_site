use std::io;

use bezotcorp_site_communication::{Error, HeaderMap, block_on};

use crate::{
    client::client,
    models::{
        OllamaModel,
        ollama_tags_response::OllamaTagsResponse,
    },
};

const OLLAMA_TAGS_ENDPOINT: &str = "http://localhost:11434/api/tags";

pub fn list_models() -> io::Result<Vec<OllamaModel>> {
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
        .into_models()
        .into_iter()
        .map(OllamaModel::from)
        .collect())
}

fn tags_error(error: Error) -> io::Error {
    io::Error::other(format!(
        "could not reach Ollama at {OLLAMA_TAGS_ENDPOINT} (is `ollama serve` running?): {error}"
    ))
}
