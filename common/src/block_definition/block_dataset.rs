use std::collections::BTreeMap;
use serde::Deserialize;
use super::BlockDefinition;

#[derive(Debug, Deserialize)]
pub struct BlockDataset {
    pub(crate) version: u32,
    pub blocks: BTreeMap<String, BlockDefinition>,
}
