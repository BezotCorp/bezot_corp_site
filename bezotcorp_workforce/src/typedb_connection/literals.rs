use std::error::Error;

use super::Connection;

impl Connection {
    fn string_literal(value: &str) -> Result<String, Box<dyn Error>> {
        if value.chars().any(char::is_control) {
            return Err("Control characters are not supported".into());
        }

        let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
        Ok(format!("\"{escaped}\""))
    }

    fn date_literal(value: &str) -> Result<&str, Box<dyn Error>> {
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

        Ok(value)
    }

    fn datetime_literal(value: &str) -> Result<&str, Box<dyn Error>> {
        if value.is_empty()
            || !value.chars().all(|character| {
                character.is_ascii_digit()
                    || matches!(character, '-' | '+' | ':' | '.' | 'T' | 'Z')
            })
        {
            return Err("Invalid datetime literal".into());
        }

        Ok(value)
    }
}
