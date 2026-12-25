use std::{collections::BTreeMap, io};

use serde::Deserialize;

use crate::invalid_data;

#[derive(Debug, Deserialize)]
pub(crate) struct BlockKnowledge {
    purpose: String,
    usage: String,
    good_examples: Vec<BTreeMap<String, String>>,
    bad_uses: Vec<String>,
}

impl BlockKnowledge {
    pub(crate) fn validate(&self, block_name: &str) -> io::Result<()> {
        let missing = if self.purpose.trim().is_empty() {
            "knowledge purpose must not be empty"
        } else if self.usage.trim().is_empty() {
            "knowledge usage must not be empty"
        } else if self.good_examples.is_empty() {
            "knowledge must contain at least one good example"
        } else if self.bad_uses.is_empty() {
            "knowledge must contain at least one bad use"
        } else {
            return Ok(());
        };

        Err(invalid_data(format!("Block \"{block_name}\" {missing}")))
    }
}
