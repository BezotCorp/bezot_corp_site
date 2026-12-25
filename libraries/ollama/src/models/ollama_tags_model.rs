use serde::Deserialize;

use crate::models::ollama_tags_model_details::OllamaTagsModelDetails;

#[derive(Debug, Deserialize)]
pub(crate) struct OllamaTagsModel {
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    details: Option<OllamaTagsModelDetails>,
    #[serde(default)]
    capabilities: Vec<String>,
}

impl OllamaTagsModel {
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn size(&self) -> u64 {
        self.size
    }

    pub(crate) fn capabilities(&self) -> &[String] {
        &self.capabilities
    }

    pub(crate) fn details(&self) -> (&str, &str) {
        self.details
            .as_ref()
            .map(|details| {
                (details.parameter_size(), details.family())
            })
            .unwrap_or_default()
    }
}
