use serde::Deserialize;
use super::FieldValueType;

#[derive(Debug, Deserialize)]
pub(crate) struct FieldRule {
    pub(crate) value_type: FieldValueType,
    pub(crate) required: bool,
}
