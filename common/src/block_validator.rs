use std::{collections::BTreeMap, io};

use serde_json::{Map, Value};

use crate::{
    block_definition::{
        BlockDataset, BlockSource, CardinalityRule,
        FieldValueType, PlacementRule,
    },
    invalid_data,
};

pub fn validate_blocks(
    value: Option<&Value>,
    entry_label: &str,
    block_dataset: &BlockDataset,
) -> io::Result<()> {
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
        let definition = block_dataset.blocks.get(block_type).ok_or_else(|| {
            invalid_data(format!("{label} has unknown type \"{block_type}\""))
        })?;

        if definition.source != BlockSource::Content {
            return Err(invalid_data(format!(
                "{label} type \"{block_type}\" is reserved for runtime assembly"
            )));
        }

        if definition.rules.placement == PlacementRule::PageStart && index != 0 {
            return Err(invalid_data(format!(
                "{label} type \"{block_type}\" must be the first block"
            )));
        }

        let count = counts.entry(block_type).or_default();
        *count += 1;
        if definition.rules.cardinality == CardinalityRule::AtMostOne && *count > 1 {
            return Err(invalid_data(format!(
                "{entry_label} contains more than one \"{block_type}\" block"
            )));
        }

        let empty_props = Map::new();
        let props = match object.get("props") {
            Some(Value::Object(props)) => props,
            Some(_) => {
                return Err(invalid_data(format!(
                    "{label} props must be an object"
                )));
            }
            None => &empty_props,
        };

        for field_name in props.keys() {
            if !definition.rules.fields.contains_key(field_name) {
                return Err(invalid_data(format!(
                    "{label} type \"{block_type}\" has unknown field \"{field_name}\""
                )));
            }
        }

        for (field_name, rule) in &definition.rules.fields {
            let field_value = props.get(field_name);

            if rule.required && field_value.is_none() {
                return Err(invalid_data(format!(
                    "{label} type \"{block_type}\" is missing required field \"{field_name}\""
                )));
            }

            if let Some(field_value) = field_value {
                validate_field_value(field_value, &rule.value_type, &label, field_name)?;
            }
        }
    }

    Ok(())
}

fn validate_field_value(
    value: &Value,
    value_type: &FieldValueType,
    block_label: &str,
    field_name: &str,
) -> io::Result<()> {
    let valid = match value_type {
        FieldValueType::String => value.as_str().is_some_and(is_filled),
        FieldValueType::HttpsUrl => value.as_str().is_some_and(|value| value.starts_with("https://") && is_filled(value)),
        FieldValueType::PositiveInteger => value.as_u64().is_some_and(|value| value > 0),
        FieldValueType::Boolean => value.is_boolean(),
        FieldValueType::CardList => value.as_array().is_some_and(|items| {
            !items.is_empty()
                && items.iter().all(|item| {
                    item.as_object().is_some_and(|item| {
                        ["title", "text"].iter().all(|field| {
                            item.get(*field)
                                .and_then(Value::as_str)
                                .is_some_and(is_filled)
                        }) && item.keys().all(|field| {
                            matches!(field.as_str(), "title" | "text" | "tool" | "href")
                        }) && ["tool", "href"].iter().all(|field| {
                            item.get(*field)
                                .is_none_or(|value| value.as_str().is_some_and(is_filled))
                        })
                    })
                })
        }),
    };

    if valid {
        Ok(())
    } else {
        Err(invalid_data(format!(
            "{block_label} field \"{field_name}\" does not satisfy {value_type:?}"
        )))
    }
}

fn is_filled(value: &str) -> bool {
    !value.trim().is_empty()
}
