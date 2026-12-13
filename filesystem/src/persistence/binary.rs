use serde::{Serialize, de::DeserializeOwned};

use crate::{Directory, Error, RelativePath, Result, WriteOutcome};

impl Directory {
    pub fn read_binary<T: DeserializeOwned>(
        &self,
        path: &RelativePath,
    ) -> Result<T> {
        let bytes = self.read(path)?;

        let (value, consumed) =
            bincode_next::serde::decode_from_slice(
                &bytes,
                bincode_next::config::standard(),
            )
            .map_err(|error| {
                Error::Deserialization(error.to_string())
            })?;

        if consumed != bytes.len() {
            return Err(Error::TrailingData);
        }

        Ok(value)
    }

    pub fn write_binary<T: Serialize>(
        &self,
        path: &RelativePath,
        value: &T,
    ) -> Result<WriteOutcome> {
        let bytes = bincode_next::serde::encode_to_vec(
            value,
            bincode_next::config::standard(),
        )
        .map_err(|error| Error::Serialization(error.to_string()))?;

        self.replace_if_changed(path, &bytes)
    }
}
