use std::io;

use bezotcorp_site_common::{CalendarDate, Timestamp, invalid_data};
use serde_json::Value;

use crate::{EdgeId, NodeId};

/// A document fetched from the graph, read field by field with explicit
/// errors when it does not have the expected shape.
pub struct GraphDocument {
    value: Value,
}

impl GraphDocument {
    pub(crate) fn new(value: Value) -> Self {
        Self { value }
    }

    pub fn text(&self, name: &str) -> io::Result<&str> {
        self.optional_text(name)?
            .ok_or_else(|| Self::invalid(name))
    }

    pub fn optional_text(&self, name: &str) -> io::Result<Option<&str>> {
        match self.value.get(name) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(text)) => Ok(Some(text)),
            Some(_) => Err(Self::invalid(name)),
        }
    }

    pub fn node_id(&self, name: &str) -> io::Result<NodeId> {
        NodeId::parse(self.text(name)?)
    }

    pub fn edge_id(&self, name: &str) -> io::Result<EdgeId> {
        EdgeId::parse(self.text(name)?)
    }

    pub fn date(&self, name: &str) -> io::Result<CalendarDate> {
        CalendarDate::parse(self.text(name)?)
    }

    pub fn optional_date(&self, name: &str) -> io::Result<Option<CalendarDate>> {
        self.optional_text(name)?
            .map(CalendarDate::parse)
            .transpose()
    }

    pub fn timestamp(&self, name: &str) -> io::Result<Timestamp> {
        serde_json::from_value(Value::String(self.text(name)?.to_string())).map_err(invalid_data)
    }

    pub fn sequence(&self, name: &str) -> io::Result<usize> {
        self.value
            .get(name)
            .and_then(Value::as_u64)
            .and_then(|sequence| usize::try_from(sequence).ok())
            .ok_or_else(|| Self::invalid(name))
    }

    pub fn into_value(self) -> Value {
        self.value
    }

    fn invalid(name: &str) -> io::Error {
        invalid_data(format!("Invalid graph document field: {name}"))
    }
}
