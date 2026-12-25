use std::{error::Error, fmt};

use bezotcorp_site_common::{CalendarDate, Timestamp, invalid_input};

use crate::{EdgeId, NodeId};

/// A value checked and written the way TypeQL expects it, so that nothing
/// unchecked can be spliced into a query.
pub struct TypeqlLiteral(String);

impl TypeqlLiteral {
    pub fn string(value: &str) -> Result<Self, Box<dyn Error>> {
        let mut literal = String::with_capacity(value.len() + 2);

        literal.push('"');

        for character in value.chars() {
            match character {
                '\\' => literal.push_str("\\\\"),
                '"' => literal.push_str("\\\""),
                '\n' => literal.push_str("\\n"),
                '\r' => literal.push_str("\\r"),
                '\t' => literal.push_str("\\t"),
                character if character.is_control() => {
                    return Err(invalid_input("Control characters are not supported").into());
                }
                character => literal.push(character),
            }
        }

        literal.push('"');

        Ok(Self(literal))
    }

    pub fn node(id: NodeId) -> Self {
        Self(format!("\"{id}\""))
    }

    pub fn edge(id: EdgeId) -> Self {
        Self(format!("\"{id}\""))
    }

    pub fn date(value: &CalendarDate) -> Self {
        Self(value.as_str().to_string())
    }

    pub(crate) fn datetime(value: Timestamp) -> Self {
        Self(value.to_string())
    }
}

impl fmt::Display for TypeqlLiteral {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
