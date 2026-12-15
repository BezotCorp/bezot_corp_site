use std::collections::BTreeMap;
use std::io;

use serde_json::Value;

#[derive(Debug)]
pub(crate) struct ToolRegistry {
    tools: BTreeMap<String, Value>,
}

impl ToolRegistry {
    pub(crate) fn new(
        catalog: Value,
        granted: &[String],
    ) -> io::Result<Self> {
        let definitions = catalog.as_array().ok_or_else(|| {
            io::Error::other("Invalid tool catalog")
        })?;

        let mut available = BTreeMap::new();

        for definition in definitions {
            let name = definition
                .get("type")
                .and_then(Value::as_str)
                .filter(|name| !name.trim().is_empty())
                .ok_or_else(|| {
                    io::Error::other("Invalid tool definition")
                })?;

            if name == "finish_session" {
                continue;
            }

            if available.insert(
                name.to_string(),
                definition.clone(),
            ).is_some() {
                return Err(io::Error::other(format!(
                    "Duplicate tool definition: {name}",
                )));
            }
        }

        let mut tools = BTreeMap::new();

        for name in granted {
            let definition = available.get(name).ok_or_else(|| {
                io::Error::other(format!(
                    "Unknown tool permission: {name}",
                ))
            })?;

            if tools.insert(
                name.clone(),
                definition.clone(),
            ).is_some() {
                return Err(io::Error::other(format!(
                    "Duplicate tool permission: {name}",
                )));
            }
        }

        Ok(Self { tools })
    }

    pub(crate) fn descriptions(&self) -> Value {
        let mut definitions: Vec<Value> =
            self.tools.values().cloned().collect();

        definitions.push(serde_json::json!({
            "type": "finish_session",
        }));

        Value::Array(definitions)
    }

    pub(crate) fn authorize<'a>(
        &self,
        action: &'a Value,
    ) -> io::Result<&'a str> {
        let name = action
            .get("type")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Missing tool name",
                )
            })?;

        if name == "finish_session"
            || self.tools.contains_key(name)
        {
            return Ok(name);
        }

        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("Tool is not available: {name}"),
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use serde_json::json;

    use crate::tools::registry::ToolRegistry;

    #[test]
    fn only_granted_tools_are_exposed() {
        let registry = ToolRegistry::new(
            json!([
                {"type": "read"},
                {"type": "write"},
            ]),
            &["read".to_string()],
        ).unwrap();

        assert_eq!(
            registry.descriptions(),
            json!([
                {"type": "read"},
                {"type": "finish_session"},
            ]),
        );
    }

    #[test]
    fn unauthorized_tools_cannot_be_executed() {
        let registry = ToolRegistry::new(
            json!([
                {"type": "read"},
                {"type": "write"},
            ]),
            &["read".to_string()],
        ).unwrap();

        let action = json!({"type": "write"});

        let error = registry.authorize(&action).unwrap_err();

        assert_eq!(
            error.kind(),
            io::ErrorKind::PermissionDenied,
        );
    }

    #[test]
    fn unknown_permissions_are_rejected() {
        assert!(
            ToolRegistry::new(
                json!([{"type": "read"}]),
                &["unknown".to_string()],
            ).is_err()
        );
    }

    #[test]
    fn duplicate_permissions_are_rejected() {
        assert!(
            ToolRegistry::new(
                json!([{"type": "read"}]),
                &["read".to_string(), "read".to_string()],
            ).is_err()
        );
    }

    #[test]
    fn collaborator_can_always_finish_session() {
        let registry = ToolRegistry::new(
            json!([]),
            &[],
        ).unwrap();

        let action = json!({"type": "finish_session"});

        assert_eq!(
            registry.authorize(&action).unwrap(),
            "finish_session",
        );
    }
}
