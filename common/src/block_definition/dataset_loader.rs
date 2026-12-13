use std::{
    collections::BTreeMap,
    io,
};

use crate::invalid_data;

use super::{
    BlockComponent, BlockDataset, FieldRule, OutputNode,
};

/// The block dataset ships inside the executables that use it: it is part of
/// their definition, not a file they look for next to the sources they were
/// built from.
const BLOCK_DATASET: &str = include_str!("../../datasets/blocks.ron");

pub fn load_block_dataset() -> io::Result<BlockDataset> {
    let dataset: BlockDataset = ron::from_str(BLOCK_DATASET).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Invalid embedded block dataset: {error}"),
        )
    })?;

    validate_dataset(&dataset)?;

    Ok(dataset)
}

fn validate_dataset(dataset: &BlockDataset) -> io::Result<()> {
    if dataset.version == 0 {
        return Err(invalid_data(
            "Block dataset version must be greater than zero",
        ));
    }

    if dataset.blocks.is_empty() {
        return Err(invalid_data(
            "Block dataset must define at least one block",
        ));
    }

    for (block_name, definition) in &dataset.blocks {
        if block_name.is_empty() {
            return Err(invalid_data("Block name must not be empty"));
        }

        if definition.knowledge.purpose.trim().is_empty() {
            return Err(invalid_data(format!(
                "Block \"{block_name}\" knowledge purpose must not be empty"
            )));
        }

        if definition.knowledge.usage.trim().is_empty() {
            return Err(invalid_data(format!(
                "Block \"{block_name}\" knowledge usage must not be empty"
            )));
        }

        if definition.knowledge.good_examples.is_empty() {
            return Err(invalid_data(format!(
                "Block \"{block_name}\" knowledge must contain at least one good example"
            )));
        }

        if definition.knowledge.bad_uses.is_empty() {
            return Err(invalid_data(format!(
                "Block \"{block_name}\" knowledge must contain at least one bad use"
            )));
        }

        validate_component(block_name, &definition.component)?;

        validate_output_node(
            block_name,
            &definition.rules.fields,
            &definition.rules.output,
        )?;
    }

    Ok(())
}

fn validate_component(block_name: &str, component: &BlockComponent) -> io::Result<()> {
    if component.module.is_empty()
        || component.module.starts_with('/')
        || component
            .module
            .split('/')
            .any(|segment| segment.is_empty() || segment == "..")
    {
        return Err(invalid_data(format!(
            "Block \"{block_name}\" has an invalid component module \"{}\"",
            component.module
        )));
    }

    let mut characters = component.export.chars();
    let valid_export = characters
        .next()
        .is_some_and(|character| character == '_' || character.is_ascii_alphabetic())
        && characters.all(|character| character == '_' || character.is_ascii_alphanumeric());

    if !valid_export {
        return Err(invalid_data(format!(
            "Block \"{block_name}\" has an invalid component export \"{}\"",
            component.export
        )));
    }

    Ok(())
}

fn validate_output_node(
    block_name: &str,
    fields: &BTreeMap<String, FieldRule>,
    node: &OutputNode,
) -> io::Result<()> {
    match node {
        OutputNode::Element { tag, children } => {
            if tag.trim().is_empty() {
                return Err(invalid_data(format!(
                    "Block \"{block_name}\" contains an element with an empty tag"
                )));
            }

            for child in children {
                validate_output_node(block_name, fields, child)?;
            }
        }

        OutputNode::Field { name } => {
            assert_known_field(block_name, fields, name)?;
        }

        OutputNode::Conditional { field, output } => {
            assert_known_field(block_name, fields, field)?;
            validate_output_node(block_name, fields, output)?;
        }

        OutputNode::Text { value } => {
            if value.trim().is_empty() {
                return Err(invalid_data(format!(
                    "Block \"{block_name}\" contains an empty output text"
                )));
            }
        }
    }

    Ok(())
}

fn assert_known_field(
    block_name: &str,
    fields: &BTreeMap<String, FieldRule>,
    field_name: &str,
) -> io::Result<()> {
    if !fields.contains_key(field_name) {
        return Err(invalid_data(format!(
            "Block \"{block_name}\" output references unknown field \"{field_name}\""
        )));
    }

    Ok(())
}
