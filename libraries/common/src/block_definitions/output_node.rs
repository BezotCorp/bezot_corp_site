use std::{collections::BTreeMap, io};

use serde::Deserialize;

use crate::block_definitions::FieldRule;
use crate::invalid_data;

#[derive(Debug, Deserialize)]
pub(crate) enum OutputNode {
    Element {
        tag: String,
        children: Vec<OutputNode>,
    },
    Field {
        name: String,
    },
    Conditional {
        field: String,
        output: Box<OutputNode>,
    },
    Text {
        value: String,
    },
}

impl OutputNode {
    pub(crate) fn validate(
        &self,
        block_name: &str,
        fields: &BTreeMap<String, FieldRule>,
    ) -> io::Result<()> {
        match self {
            Self::Element { tag, children } => {
                if tag.trim().is_empty() {
                    return Err(invalid_data(format!(
                        "Block \"{block_name}\" contains an element with an empty tag"
                    )));
                }

                children
                    .iter()
                    .try_for_each(|child| child.validate(block_name, fields))
            }
            Self::Field { name } => Self::require_known_field(block_name, fields, name),
            Self::Conditional { field, output } => {
                Self::require_known_field(block_name, fields, field)?;
                output.validate(block_name, fields)
            }
            Self::Text { value } if value.trim().is_empty() => Err(invalid_data(format!(
                "Block \"{block_name}\" contains an empty output text"
            ))),
            Self::Text { .. } => Ok(()),
        }
    }

    fn require_known_field(
        block_name: &str,
        fields: &BTreeMap<String, FieldRule>,
        field_name: &str,
    ) -> io::Result<()> {
        if fields.contains_key(field_name) {
            Ok(())
        } else {
            Err(invalid_data(format!(
                "Block \"{block_name}\" output references unknown field \"{field_name}\""
            )))
        }
    }
}
