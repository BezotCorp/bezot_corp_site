use serde::{Serialize, de::DeserializeOwned};

use crate::{Directory, Error, RelativePath, Result, WriteOutcome};

impl Directory {
    pub fn read_ron<T: DeserializeOwned>(
        &self,
        path: &RelativePath,
    ) -> Result<T> {
        ron::de::from_bytes(&self.read(path)?)
            .map_err(|error| Error::Deserialization(error.to_string()))
    }

    pub fn write_ron<T: Serialize>(
        &self,
        path: &RelativePath,
        value: &T,
    ) -> Result<WriteOutcome> {
        let mut contents = ron::ser::to_string_pretty(
            value,
            ron::ser::PrettyConfig::default(),
        )
        .map_err(|error| Error::Serialization(error.to_string()))?;

        contents.push('\n');

        self.replace_if_changed(path, contents.as_bytes())
    }
}
