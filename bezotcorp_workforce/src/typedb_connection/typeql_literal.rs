use std::{error::Error, fmt};

/// A value checked and written the way TypeQL expects it, so that nothing
/// unchecked can be spliced into a query.
pub(crate) struct TypeqlLiteral(String);

impl TypeqlLiteral {
    pub(crate) fn string(value: &str) -> Result<Self, Box<dyn Error>> {
        if value.chars().any(char::is_control) {
            return Err("Control characters are not supported".into());
        }

        let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
        Ok(Self(format!("\"{escaped}\"")))
    }

    pub(crate) fn date(value: &str) -> Result<Self, Box<dyn Error>> {
        if value.len() != 10
            || !value.chars().enumerate().all(|(index, character)| {
                if matches!(index, 4 | 7) {
                    character == '-'
                } else {
                    character.is_ascii_digit()
                }
            })
        {
            return Err("Invalid date literal".into());
        }

        Ok(Self(value.to_string()))
    }

    pub(crate) fn datetime(value: &str) -> Result<Self, Box<dyn Error>> {
        if value.is_empty()
            || !value.chars().all(|character| {
                character.is_ascii_digit()
                    || matches!(character, '-' | '+' | ':' | '.' | 'T' | 'Z')
            })
        {
            return Err("Invalid datetime literal".into());
        }

        Ok(Self(value.to_string()))
    }
}

impl fmt::Display for TypeqlLiteral {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
