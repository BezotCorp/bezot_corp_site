#![forbid(unsafe_code)]

mod directory;
mod error;
mod file;
mod hash;
mod path;
mod persistence;

pub use directory::Directory;
pub use error::{Error, Result};
pub use file::WriteOutcome;
pub use hash::Sha256Digest;
pub use path::RelativePath;

pub use directory::UnsupportedEntryPolicy;

pub use directory::EntryKind;

pub use path::open_file_location;
