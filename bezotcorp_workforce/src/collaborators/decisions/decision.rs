use serde::Deserialize;

use serde_json::Value;

#[derive(Debug, Deserialize)]
pub(crate) struct Decision {
    motivation: String,
    action: Value,
}

impl Decision {
    pub(crate) fn into_parts(self) -> (String, Value) {
        (self.motivation, self.action)
    }
}
