use std::io;

const MAXIMUM_BYTES: usize = 32 * 1024;

pub(crate) struct EditorialInstructions<'a> {
    text: &'a str,
}

impl<'a> EditorialInstructions<'a> {
    pub(crate) fn parse(text: &'a str) -> io::Result<Self> {
        if text.trim().is_empty() || text.len() > MAXIMUM_BYTES {
            return Err(io::Error::other("Invalid editorial instructions"));
        }

        Ok(Self { text })
    }

    pub(crate) fn as_str(&self) -> &'a str {
        self.text
    }
}
