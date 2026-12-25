use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(crate) struct OllamaGenerateResponse {
    response: String,
}

impl OllamaGenerateResponse {
    pub(crate) fn into_response(self) -> String {
        self.response
    }
}
