use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EditorialRequest {
    pub(crate) model: String,
    pub(crate) author: String,
    pub(crate) persona: Option<String>,
    pub(crate) topic: Option<String>,
}
