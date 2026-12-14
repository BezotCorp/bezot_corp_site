use std::{io, process::ExitStatus};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] io::Error),

    #[error(transparent)]
    Http(#[from] reqwest::Error),

    #[error(transparent)]
    Json(#[from] serde_json::Error),

    #[error("operation timed out")]
    Timeout,

    #[error("invalid configuration: {0}")]
    InvalidConfiguration(&'static str),

    #[error("message exceeds the configured size limit of {0} bytes")]
    MessageTooLarge(usize),

    #[error("communication channel closed unexpectedly")]
    ChannelClosed,

    #[error("communication session is no longer usable")]
    SessionClosed,

    #[error("process exited unsuccessfully: {0}")]
    ProcessFailed(ExitStatus),

    #[error("executable not found: {0}")]
    ExecutableNotFound(String),

    #[error("unexpected HTTP status: {0}")]
    HttpStatus(u16),
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<Error> for std::io::Error {
    fn from(error: Error) -> Self {
        match error {
            Error::Io(error) => error,
            error @ Error::Timeout => {
                Self::new(std::io::ErrorKind::TimedOut, error)
            }
            error @ Error::InvalidConfiguration(_) => {
                Self::new(std::io::ErrorKind::InvalidInput, error)
            }
            error @ Error::ExecutableNotFound(_) => {
                Self::new(std::io::ErrorKind::NotFound, error)
            }
            error => Self::other(error),
        }
    }
}
