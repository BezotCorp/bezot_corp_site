#![forbid(unsafe_code)]

mod directories;
mod error;
mod files;
mod hash;
mod paths;
mod persistence;

pub use directories::Directory;
pub use directories::EntryKind;
pub use directories::TemporaryDirectory;
pub use directories::UnsupportedEntryPolicy;
pub use error::{Error, Result};
pub use files::{File, FileLock, WriteOutcome};
pub use hash::Sha256Digest;
pub use paths::RelativePath;
pub use paths::open_file_location;
pub use persistence::JsonIndentation;
pub use persistence::{Binary, Json, Ron};

pub use paths::PathOperations;
