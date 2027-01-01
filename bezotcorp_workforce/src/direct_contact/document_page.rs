use std::{
    hash::{DefaultHasher, Hash, Hasher},
    io,
};

use bezotcorp_site_common::invalid_data;
use serde_json::{Value, json};

const PAGE_BYTES: usize = 2048;

/// A bounded UTF-8 excerpt of an authenticated document. The stamp detects
/// a moving document between pages; it is not an authorization credential.
pub(crate) struct DocumentPage;

impl DocumentPage {
    pub(crate) fn read(
        document: &Value,
        offset: usize,
        expected: Option<&str>,
    ) -> io::Result<Value> {
        let content = serde_json::to_string_pretty(document).map_err(invalid_data)?;
        let mut digest = DefaultHasher::new();
        content.hash(&mut digest);
        let stamp = format!("{:016x}", digest.finish());

        if expected.is_some_and(|expected| expected != stamp.as_str())
            || (offset != 0 && expected.is_none())
        {
            return Err(invalid_data(
                "Private document changed; restart from offset zero",
            ));
        }
        if offset > content.len() || !content.is_char_boundary(offset) {
            return Err(invalid_data("Invalid private document offset"));
        }

        let mut end = offset.saturating_add(PAGE_BYTES).min(content.len());
        while !content.is_char_boundary(end) {
            end -= 1;
        }

        Ok(json!({
            "stamp": stamp,
            "offset": offset,
            "next_offset": (end < content.len()).then_some(end),
            "total_bytes": content.len(),
            "content": &content[offset..end],
        }))
    }
}
