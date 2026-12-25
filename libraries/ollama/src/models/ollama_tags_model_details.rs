use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(crate) struct OllamaTagsModelDetails {
    #[serde(default)]
    parameter_size: String,
    #[serde(default)]
    family: String,
}

impl OllamaTagsModelDetails {
    pub(crate) fn parameter_size(&self) -> &str {
        &self.parameter_size
    }

    pub(crate) fn family(&self) -> &str {
        &self.family
    }
}
