use std::collections::{BTreeMap, BTreeSet};
use std::io;

use crate::invalid_input::invalid_input;
use serde_json::Value;

#[derive(Debug)]
pub(crate) struct ToolRegistry {
    tools: BTreeMap<String, Value>,
}

impl ToolRegistry {
    pub(crate) fn new(catalog: Value, granted: &[String]) -> io::Result<Self> {
        let definitions = catalog
            .as_array()
            .ok_or_else(|| io::Error::other("Invalid tool catalog"))?;

        let mut available = BTreeMap::new();

        for definition in definitions {
            let name = definition
                .get("type")
                .and_then(Value::as_str)
                .filter(|name| !name.trim().is_empty())
                .ok_or_else(|| io::Error::other("Invalid tool definition"))?;

            if name == "finish_session" {
                continue;
            }

            if available
                .insert(name.to_string(), definition.clone())
                .is_some()
            {
                return Err(io::Error::other(format!(
                    "Duplicate tool definition: {name}",
                )));
            }
        }

        let mut tools = BTreeMap::new();

        for name in granted {
            let definition = available
                .get(name)
                .ok_or_else(|| io::Error::other(format!("Unknown tool permission: {name}",)))?;

            if tools.insert(name.clone(), definition.clone()).is_some() {
                return Err(io::Error::other(format!(
                    "Duplicate tool permission: {name}",
                )));
            }
        }

        Ok(Self { tools })
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }

    pub(crate) fn names(&self) -> BTreeSet<String> {
        self.tools.keys().cloned().collect()
    }

    pub(crate) fn descriptions(&self) -> Value {
        let mut definitions: Vec<Value> = self.tools.values().cloned().collect();

        definitions.push(serde_json::json!({
            "type": "finish_session",
        }));

        definitions.push(serde_json::json!({
            "type": "read_session_result",
            "result_id": 1,
            "offset": 0,
        }));

        Value::Array(definitions)
    }

    pub(crate) fn authorize<'a>(&self, action: &'a Value) -> io::Result<&'a str> {
        let name = action
            .get("type")
            .and_then(Value::as_str)
            .ok_or_else(|| invalid_input("Missing tool name"))?;

        if name == "finish_session" || self.tools.contains_key(name) {
            return Ok(name);
        }

        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("Tool is not available: {name}"),
        ))
    }
}
