use std::{fmt, io};

use crate::invalid_input::invalid_input;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RepositoryName {
    value: String,
}

impl RepositoryName {
    pub(crate) fn parse(value: &str) -> io::Result<Self> {
        let Some((owner, name)) = value.split_once('/') else {
            return Err(invalid_input("Forge repository must be owner/name"));
        };

        let valid = |part: &str| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        };

        if !valid(owner)
            || !valid(name)
            || owner.contains("..")
            || name.contains("..")
            || owner == "."
            || name == "."
        {
            return Err(invalid_input("Invalid forge repository name"));
        }

        Ok(Self {
            value: value.to_string(),
        })
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.value
    }

    pub(crate) fn belongs_to(&self, account: &str) -> bool {
        self.value.starts_with(&format!("{account}/"))
    }
}

impl fmt::Display for RepositoryName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.value)
    }
}
