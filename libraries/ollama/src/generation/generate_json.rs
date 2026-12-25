use std::io;

use bezotcorp_site_communication::{Error, HeaderMap, block_on};
use serde_json::{Value, json};

use crate::{
    client::client,
    generation::ollama_generate_response::OllamaGenerateResponse,
    inference_gate::InferenceGate,
};

const OLLAMA_GENERATE_ENDPOINT: &str = "http://localhost:11434/api/generate";

pub fn generate_json(model: &str, prompt: &str) -> io::Result<Value> {
    let _gate = InferenceGate::acquire()?;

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

    let response = body.into_response();

    serde_json::from_str(&response).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "model {model} returned invalid JSON: {error}"
            ),
        )
    })
}

fn ollama_error(error: Error) -> io::Error {
    io::Error::other(format!(
        "could not reach Ollama at {OLLAMA_GENERATE_ENDPOINT} (is `ollama serve` running and is the model pulled?): {error}"
    ))
}
