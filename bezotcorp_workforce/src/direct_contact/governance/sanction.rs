use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Sanction {
    pub(crate) code: String,
    pub(crate) description: String,
}
