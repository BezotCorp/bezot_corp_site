use serde::Deserialize;

use crate::models::ollama_tags_model::OllamaTagsModel;

#[derive(Debug, Deserialize)]
pub(crate) struct OllamaTagsResponse {
    models: Vec<OllamaTagsModel>,
}

impl OllamaTagsResponse {
    pub(crate) fn into_models(self) -> Vec<OllamaTagsModel> {
        self.models
    }
}
