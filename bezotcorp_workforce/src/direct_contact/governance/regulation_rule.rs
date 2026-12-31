use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RegulationRule {
    pub(crate) code: String,
    pub(crate) text: String,
    pub(crate) sanctions: Vec<String>,
}
