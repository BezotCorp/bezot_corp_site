use std::{collections::BTreeMap, io};

use serde::Deserialize;
use serde_json::{Map, Value};

use crate::block_definitions::{CardinalityRule, FieldRule, OutputNode, PlacementRule};
use crate::invalid_data;

#[derive(Debug, Deserialize)]
pub(crate) struct BlockRules {
    placement: PlacementRule,
    cardinality: CardinalityRule,
    fields: BTreeMap<String, FieldRule>,
    output: OutputNode,
}

impl BlockRules {
    pub(crate) fn allows_index(&self, index: usize) -> bool {
        self.placement.allows(index)
    }

    pub(crate) fn allows_count(&self, count: usize) -> bool {
        self.cardinality.allows(count)
    }

    pub(crate) fn validate_output(&self, block_name: &str) -> io::Result<()> {
        self.output.validate(block_name, &self.fields)
    }

    pub(crate) fn validate_props(
        &self,
        block_label: &str,
        block_type: &str,
        props: Option<&Value>,
    ) -> io::Result<()> {
        let empty_props = Map::new();
        let props = match props {
            Some(Value::Object(props)) => props,
            Some(_) => {
                return Err(invalid_data(format!(
                    "{block_label} props must be an object"
                )));
            }
            None => &empty_props,
        };

        for field_name in props.keys() {
            if !self.fields.contains_key(field_name) {
                return Err(invalid_data(format!(
                    "{block_label} type \"{block_type}\" has unknown field \"{field_name}\""
                )));
            }
        }

        for (field_name, rule) in &self.fields {
            match props.get(field_name) {
                Some(value) => rule.validate(value, block_label, field_name)?,
                None if rule.is_required() => {
                    return Err(invalid_data(format!(
                        "{block_label} type \"{block_type}\" is missing required field \"{field_name}\""
                    )));
                }
                None => {}
            }
        }

        Ok(())
    }
}
