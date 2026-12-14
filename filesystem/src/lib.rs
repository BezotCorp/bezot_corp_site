#![forbid(unsafe_code)]

mod directories;
mod error;
mod file;
mod hash;
mod path;
mod persistence;

pub use directories::Directory;
pub use error::{Error, Result};
pub use file::{File, WriteOutcome};
pub use hash::Sha256Digest;
pub use path::RelativePath;
pub use directories::UnsupportedEntryPolicy;
pub use directories::EntryKind;
pub use persistence::JsonIndentation;
pub use directories::TemporaryDirectory;
pub use path::open_file_location;

pub use persistence::{Binary, Json, Ron};
