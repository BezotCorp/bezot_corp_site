use serde::{Deserialize, Serialize};

use crate::models::ollama_tags_model::OllamaTagsModel;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OllamaModel {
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

impl OllamaModel {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn parameter_size(&self) -> &str {
        &self.parameter_size
    }

    pub fn family(&self) -> &str {
        &self.family
    }

    pub fn size_bytes(&self) -> u64 {
        self.size_bytes
    }

    pub fn capabilities(&self) -> &[String] {
        &self.capabilities
    }
}


impl From<OllamaTagsModel> for OllamaModel {
    fn from(entry: OllamaTagsModel) -> Self {
        let (parameter_size, family) = entry.details();

        Self {
            name: entry.name().to_owned(),
            parameter_size: parameter_size.to_owned(),
            family: family.to_owned(),
            size_bytes: entry.size(),
            capabilities: entry.capabilities().to_vec(),
        }
    }
}
