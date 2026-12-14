use crate::{Directory, RelativePath};
use std::{fmt, io::Read};

use sha2::{Digest, Sha256};

use crate::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sha256Digest([u8; 32]);

impl Sha256Digest {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }

    pub fn from_reader(mut reader: impl Read) -> Result<Self> {
        let mut hasher = Sha256::new();
        let mut buffer = [0_u8; 65536];

        loop {
            let count = reader.read(&mut buffer)?;

            if count == 0 {
                break;
            }

            hasher.update(&buffer[..count]);
        }

        Ok(Self(hasher.finalize().into()))
    }

    pub fn from_file(
        directory: &Directory,
        path: &RelativePath,
    ) -> Result<Self> {
        Self::from_reader(directory.handle().open(path)?)
    }
}

impl fmt::Display for Sha256Digest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&hex::encode(self.0))
    }
}
