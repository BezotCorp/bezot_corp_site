use std::{io, path::PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid relative path: {0}")]
    InvalidPath(PathBuf),

    #[error("unsupported filesystem entry: {0}")]
    UnsupportedEntry(PathBuf),

    #[error("serialization failed: {0}")]
    Serialization(String),

    #[error("deserialization failed: {0}")]
    Deserialization(String),

    #[error("unexpected trailing binary data")]
    TrailingData,

    #[error(transparent)]
    Io(#[from] io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<Error> for std::io::Error {
    fn from(error: Error) -> Self {
        match error {
            Error::Io(error) => error,
            error @ Error::InvalidPath(_) => {
                Self::new(std::io::ErrorKind::InvalidInput, error)
            }
            error => Self::new(std::io::ErrorKind::InvalidData, error),
        }
    }
}
