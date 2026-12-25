use std::io;

use serde::Deserialize;

use crate::invalid_data;

#[derive(Debug, Deserialize)]
pub struct BlockComponent {
    module: String,
    export: String,
}

impl BlockComponent {
    pub fn module(&self) -> &str {
        &self.module
    }

    pub fn export(&self) -> &str {
        &self.export
    }

    pub(crate) fn validate(&self, block_name: &str) -> io::Result<()> {
        if self.module.is_empty()
            || self.module.starts_with('/')
            || self
                .module
                .split('/')
                .any(|segment| segment.is_empty() || segment == "..")
        {
            return Err(invalid_data(format!(
                "Block \"{block_name}\" has an invalid component module \"{}\"",
                self.module
            )));
        }

        let mut characters = self.export.chars();
        let valid_export = characters
            .next()
            .is_some_and(|character| character == '_' || character.is_ascii_alphabetic())
            && characters.all(|character| character == '_' || character.is_ascii_alphanumeric());

        if valid_export {
            Ok(())
        } else {
            Err(invalid_data(format!(
                "Block \"{block_name}\" has an invalid component export \"{}\"",
                self.export
            )))
        }
    }
}
