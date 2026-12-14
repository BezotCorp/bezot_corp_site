use std::io::{ErrorKind, Read};

use crate::{Directory, Error, RelativePath, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteOutcome {
    Written,
    Unchanged,
}

impl Directory {
    /// Avoids replacing identical contents without loading the existing
    /// file entirely into memory.
    ///
    /// This operation is not a compare-and-swap transaction.
    pub fn replace_if_changed(
        &self,
        path: &RelativePath,
        contents: &[u8],
    ) -> Result<WriteOutcome> {
        match self.handle().symlink_metadata(path) {
            Ok(metadata) if !metadata.is_file() => {
                return Err(Error::UnsupportedEntry(
                    path.as_ref().to_path_buf(),
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        match self.handle().open(path) {
            Ok(mut file) => {
                if file.metadata()?.len() == contents.len() as u64 {
                    let mut buffer = [0_u8; 65536];
                    let mut identical = true;

                    for chunk in contents.chunks(buffer.len()) {
                        match file.read_exact(&mut buffer[..chunk.len()]) {
                            Ok(()) => {}
                            Err(error)
                                if error.kind() == ErrorKind::UnexpectedEof =>
                            {
                                identical = false;
                                break;
                            }
                            Err(error) => return Err(error.into()),
                        }

                        if buffer[..chunk.len()] != *chunk {
                            identical = false;
                            break;
                        }
                    }

                    if identical && file.read(&mut buffer[..1])? == 0 {
                        return Ok(WriteOutcome::Unchanged);
                    }
                }
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        self.replace(path, contents)?;

        Ok(WriteOutcome::Written)
    }
}
