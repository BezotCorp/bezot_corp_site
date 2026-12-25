use serde::{Serialize, de::DeserializeOwned};
use serde_json::ser::{PrettyFormatter, Serializer};

use crate::{Directory, Error, JsonIndentation, RelativePath, Result, WriteOutcome, File};

pub struct Json;

impl Json {
    pub fn read<T: DeserializeOwned>(
        directory: &Directory,
        path: &RelativePath,
    ) -> Result<T> {
        serde_json::from_slice(&File::read(directory, path)?)
            .map_err(|error| Error::Deserialization(error.to_string()))
    }

    /// Writes pretty-printed JSON indented with two spaces and
    /// terminated by a newline.
    pub fn write<T: Serialize>(
        directory: &Directory,
        path: &RelativePath,
        value: &T,
    ) -> Result<WriteOutcome> {
        Self::write_indented(directory, path, value, JsonIndentation::Spaces(2))
    }

    /// Writes pretty-printed JSON with an explicit indentation and
    /// terminated by a newline.
    ///
    /// Map keys keep the order produced by the serialized value.
    pub fn write_indented<T: Serialize>(
        directory: &Directory,
        path: &RelativePath,
        value: &T,
        indentation: JsonIndentation,
    ) -> Result<WriteOutcome> {
        let unit = match indentation {
            JsonIndentation::Spaces(count) => vec![b' '; usize::from(count)],
            JsonIndentation::Tab => vec![b'\t'],
        };
        let mut bytes = Vec::new();
        let mut serializer = Serializer::with_formatter(
            &mut bytes,
            PrettyFormatter::with_indent(&unit),
        );

        value
            .serialize(&mut serializer)
            .map_err(|error| Error::Serialization(error.to_string()))?;

        bytes.push(b'\n');

        File::replace_if_changed(directory, path, &bytes)
    }
}
