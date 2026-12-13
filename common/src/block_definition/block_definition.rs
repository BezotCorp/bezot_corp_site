use serde::Deserialize;
use super::{BlockComponent, BlockKnowledge, BlockRules, BlockSource};

#[derive(Debug, Deserialize)]
pub struct BlockDefinition {
    pub(crate) source: BlockSource,
    pub component: BlockComponent,
    pub(crate) rules: BlockRules,
    pub(crate) knowledge: BlockKnowledge,
}
