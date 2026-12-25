use serde::{Serialize, de::DeserializeOwned};
use tokio::io::{AsyncBufRead, AsyncBufReadExt};

use crate::{Error, Result};

pub(crate) fn encode<T: Serialize + ?Sized>(
    message: &T,
    limit: usize,
) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec(message)?;

    if bytes.len() > limit {
        return Err(Error::MessageTooLarge(limit));
    }

    bytes.push(b'\n');

    Ok(bytes)
}

pub(crate) async fn decode<T: DeserializeOwned>(
    reader: &mut (impl AsyncBufRead + Unpin),
    limit: usize,
) -> Result<T> {
    let mut message = Vec::new();

    loop {
        let buffer = reader.fill_buf().await?;

        if buffer.is_empty() {
            return Err(Error::ChannelClosed);
        }

        let newline = buffer.iter().position(|byte| *byte == b'\n');
        let count = newline.unwrap_or(buffer.len());

        if count > limit.saturating_sub(message.len()) {
            return Err(Error::MessageTooLarge(limit));
        }

        message.extend_from_slice(&buffer[..count]);

        if newline.is_some() {
            reader.consume(count + 1);
            return Ok(serde_json::from_slice(&message)?);
        }

        reader.consume(count);
    }
}
