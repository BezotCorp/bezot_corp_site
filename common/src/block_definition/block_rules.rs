use std::collections::BTreeMap;
use serde::Deserialize;
use super::{CardinalityRule, FieldRule, OutputNode, PlacementRule};

#[derive(Debug, Deserialize)]
pub(crate) struct BlockRules {
    pub(crate) placement: PlacementRule,
    pub(crate) cardinality: CardinalityRule,
    pub(crate) fields: BTreeMap<String, FieldRule>,
    pub(crate) output: OutputNode,
}
