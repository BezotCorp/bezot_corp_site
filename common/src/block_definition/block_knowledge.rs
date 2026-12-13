use std::collections::BTreeMap;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(crate) struct BlockKnowledge {
    pub(crate) purpose: String,
    pub(crate) usage: String,
    pub(crate) good_examples: Vec<BTreeMap<String, String>>,
    pub(crate) bad_uses: Vec<String>,
}
