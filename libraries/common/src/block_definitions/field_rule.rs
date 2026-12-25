use std::io;

use serde::Deserialize;
use serde_json::Value;

use crate::block_definitions::FieldValueType;
use crate::invalid_data;

#[derive(Debug, Deserialize)]
pub(crate) struct FieldRule {
    value_type: FieldValueType,
    required: bool,
}

impl FieldRule {
    pub(crate) fn is_required(&self) -> bool {
        self.required
    }

    pub(crate) fn validate(
        &self,
        value: &Value,
        block_label: &str,
        field_name: &str,
    ) -> io::Result<()> {
        if self.value_type.accepts(value) {
            Ok(())
        } else {
            Err(invalid_data(format!(
                "{block_label} field \"{field_name}\" does not satisfy {:?}",
                self.value_type
            )))
        }
    }
}
