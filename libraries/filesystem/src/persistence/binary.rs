use serde::{Serialize, de::DeserializeOwned};

use crate::{Directory, Error, RelativePath, Result, WriteOutcome, File};

pub struct Binary;

impl Binary {
    pub fn read<T: DeserializeOwned>(
        directory: &Directory,
        path: &RelativePath,
    ) -> Result<T> {
        let bytes = File::read(directory, path)?;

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

    pub fn write<T: Serialize>(
        directory: &Directory,
        path: &RelativePath,
        value: &T,
    ) -> Result<WriteOutcome> {
        let bytes = bincode_next::serde::encode_to_vec(
            value,
            bincode_next::config::standard(),
        )
        .map_err(|error| Error::Serialization(error.to_string()))?;

        File::replace_if_changed(directory, path, &bytes)
    }
}
