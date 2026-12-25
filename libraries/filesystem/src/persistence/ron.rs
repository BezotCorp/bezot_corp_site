use serde::{Serialize, de::DeserializeOwned};

use crate::{Directory, Error, RelativePath, Result, WriteOutcome, File};

pub struct Ron;

impl Ron {
    pub fn read<T: DeserializeOwned>(
        directory: &Directory,
        path: &RelativePath,
    ) -> Result<T> {
        ron::de::from_bytes(&File::read(directory, path)?)
            .map_err(|error| Error::Deserialization(error.to_string()))
    }

    pub fn write<T: Serialize>(
        directory: &Directory,
        path: &RelativePath,
        value: &T,
    ) -> Result<WriteOutcome> {
        let mut contents = ron::ser::to_string_pretty(
            value,
            ron::ser::PrettyConfig::default(),
        )
        .map_err(|error| Error::Serialization(error.to_string()))?;

        contents.push('\n');

        File::replace_if_changed(directory, path, contents.as_bytes())
    }
}
