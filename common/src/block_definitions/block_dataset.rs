use std::{collections::BTreeMap, io};

use serde::Deserialize;
use serde_json::Value;

use crate::block_definitions::{BlockComponent, BlockDefinition};
use crate::invalid_data;

#[derive(Debug, Deserialize)]
pub struct BlockDataset {
    version: u32,
    blocks: BTreeMap<String, BlockDefinition>,
}

impl BlockDataset {
    /// The block dataset ships inside the executables that use it: it is part
    /// of their definition, not a file they look for next to the sources they
    /// were built from.
    const EMBEDDED: &str = include_str!("../../datasets/blocks.ron");

    pub fn load() -> io::Result<Self> {
        let dataset: Self = ron::from_str(Self::EMBEDDED)
            .map_err(|error| invalid_data(format!("Invalid embedded block dataset: {error}")))?;

        dataset.validate_definitions()?;

        Ok(dataset)
    }

    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }

    pub fn components(&self) -> impl Iterator<Item = (&str, &BlockComponent)> {
        self.blocks
            .iter()
            .map(|(name, definition)| (name.as_str(), definition.component()))
    }

    pub fn validate_blocks(&self, value: Option<&Value>, entry_label: &str) -> io::Result<()> {
        let blocks = value
            .and_then(Value::as_array)
            .ok_or_else(|| invalid_data(format!("{entry_label} blocks must be an array")))?;
        let mut counts = BTreeMap::<&str, usize>::new();

        for (index, block) in blocks.iter().enumerate() {
            let label = format!("{entry_label} block {index}");
            let object = block
                .as_object()
                .ok_or_else(|| invalid_data(format!("{label} must be an object")))?;
            let block_type = object
                .get("type")
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| invalid_data(format!("{label}.type must be a string")))?;
            let definition = self.blocks.get(block_type).ok_or_else(|| {
                invalid_data(format!("{label} has unknown type \"{block_type}\""))
            })?;
            let count = counts.entry(block_type).or_default();
            *count += 1;

            definition.validate_position(&label, entry_label, block_type, index, *count)?;
            definition.validate_props(&label, block_type, object.get("props"))?;
        }

        Ok(())
    }

    fn validate_definitions(&self) -> io::Result<()> {
        if self.version == 0 {
            return Err(invalid_data(
                "Block dataset version must be greater than zero",
            ));
        }

        if self.blocks.is_empty() {
            return Err(invalid_data("Block dataset must define at least one block"));
        }

        for (name, definition) in &self.blocks {
            if name.is_empty() {
                return Err(invalid_data("Block name must not be empty"));
            }

            definition.validate(name)?;
        }

        Ok(())
    }
}
