use std::io;

use serde::Serialize;
use serde_json::{json, Value};

const MAXIMUM_RESULTS: usize = 6;
const MAXIMUM_BYTES: usize = 8 * 1024;

#[derive(Default, Serialize)]
#[serde(transparent)]
pub(crate) struct ResultHistory {
    results: Vec<Value>,
}

impl ResultHistory {
    pub(crate) fn remember(&mut self, mut result: Value) -> io::Result<()> {
        let bytes = serde_json::to_vec(&result).map_err(io::Error::other)?;

        if bytes.len() + 2 > MAXIMUM_BYTES {
            result = json!({
                "action": result.get("action"),
                "success": result.get("success"),
                "truncated": true,
                "original_bytes": bytes.len(),
            });
        }

        self.results.push(result);

        while self.results.len() > MAXIMUM_RESULTS
            || serde_json::to_vec(&self.results)
                .map_err(io::Error::other)?
                .len()
                > MAXIMUM_BYTES
        {
            self.results.remove(0);
        }

        Ok(())
    }
}
