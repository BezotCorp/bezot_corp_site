use crate::{Directory, RelativePath, Result};

impl Directory {
    pub fn read(&self, path: &RelativePath) -> Result<Vec<u8>> {
        Ok(self.handle().read(path)?)
    }

    pub fn read_string(&self, path: &RelativePath) -> Result<String> {
        Ok(self.handle().read_to_string(path)?)
    }

    pub fn file_size(&self, path: &RelativePath) -> Result<u64> {
        Ok(self.handle().metadata(path)?.len())
    }
}
