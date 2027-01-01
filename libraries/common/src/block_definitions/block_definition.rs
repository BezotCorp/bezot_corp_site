use std::io;

use serde::Deserialize;
use serde_json::Value;

use crate::block_definitions::{BlockComponent, BlockKnowledge, BlockRules, BlockSource};
use crate::invalid_data;

#[derive(Debug, Deserialize)]
pub(crate) struct BlockDefinition {
    source: BlockSource,
    component: BlockComponent,
    rules: BlockRules,
    knowledge: BlockKnowledge,
}

impl BlockDefinition {
    pub(crate) fn component(&self) -> &BlockComponent {
        &self.component
    }

    pub(crate) fn validate(&self, block_name: &str) -> io::Result<()> {
        self.knowledge.validate(block_name)?;
        self.component.validate(block_name)?;
        self.rules.validate_output(block_name)
    }

    pub(crate) fn validate_position(
        &self,
        block_label: &str,
        entry_label: &str,
        block_type: &str,
        index: usize,
        count: usize,
    ) -> io::Result<()> {
        if !self.source.is_content() {
            return Err(invalid_data(format!(
                "{block_label} type \"{block_type}\" is reserved for runtime assembly"
            )));
        }

        if !self.rules.allows_index(index) {
            return Err(invalid_data(format!(
                "{block_label} type \"{block_type}\" must be the first block"
            )));
        }

        if !self.rules.allows_count(count) {
            return Err(invalid_data(format!(
                "{entry_label} contains more than one \"{block_type}\" block"
            )));
        }

        Ok(())
    }

    pub(crate) fn validate_props(
        &self,
        block_label: &str,
        block_type: &str,
        props: Option<&Value>,
    ) -> io::Result<()> {
        self.rules.validate_props(block_label, block_type, props)
    }
}
