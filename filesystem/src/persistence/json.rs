use serde::{Serialize, de::DeserializeOwned};

use crate::{Directory, Error, RelativePath, Result, WriteOutcome};

impl Directory {
    pub fn read_json<T: DeserializeOwned>(
        &self,
        path: &RelativePath,
    ) -> Result<T> {
        serde_json::from_slice(&self.read(path)?)
            .map_err(|error| Error::Deserialization(error.to_string()))
    }

    pub fn write_json<T: Serialize>(
        &self,
        path: &RelativePath,
        value: &T,
    ) -> Result<WriteOutcome> {
        let mut bytes = serde_json::to_vec_pretty(value)
            .map_err(|error| Error::Serialization(error.to_string()))?;

        bytes.push(b'\n');

        self.replace_if_changed(path, &bytes)
    }
}
