use std::collections::VecDeque;
use std::io;

use serde::Serialize;
use serde_json::{Value, json};

use crate::invalid_input::invalid_input;

const MAXIMUM_RESULTS: usize = 6;
const MAXIMUM_BYTES: usize = 8 * 1024;
const MAXIMUM_RETAINED_BYTES: usize = 2 * 1024 * 1024;
const PAGE_BYTES: usize = 2048;

#[derive(Default, Serialize)]
#[serde(transparent)]
pub(crate) struct ResultHistory {
    results: Vec<Value>,
    #[serde(skip)]
    retained: VecDeque<(u64, String, usize)>,
    #[serde(skip)]
    retained_bytes: usize,
    #[serde(skip)]
    next_id: u64,
}

impl ResultHistory {
    pub(crate) fn remember(&mut self, mut result: Value) -> io::Result<()> {
        let mut content = serde_json::to_string(&result).map_err(io::Error::other)?;

        if content.len() > MAXIMUM_BYTES - 2 {
            let original_bytes = content.len();
            content.truncate(Self::boundary(&content, MAXIMUM_RETAINED_BYTES));
            let available_bytes = content.len();
            self.next_id = self
                .next_id
                .checked_add(1)
                .ok_or_else(|| io::Error::other("Session result identifier exhausted"))?;

            while self.retained.len() >= MAXIMUM_RESULTS
                || self.retained_bytes + available_bytes > MAXIMUM_RETAINED_BYTES
            {
                if let Some((_, previous, _)) = self.retained.pop_front() {
                    self.retained_bytes -= previous.len();
                } else {
                    break;
                }
            }

            self.retained_bytes += available_bytes;
            self.retained
                .push_back((self.next_id, content, original_bytes));

            result = json!({
                "action": result.get("action"),
                "success": result.get("success"),
                "result_id": self.next_id,
                "available_bytes": available_bytes,
                "original_bytes": original_bytes,
                "complete": available_bytes == original_bytes,
                "read_action": "read_session_result",
                "offset": 0,
            });
        }

        self.results.push(result);

        while self.results.len() > MAXIMUM_RESULTS
            || serde_json::to_vec(&self.results)
                .map_err(io::Error::other)?
                .len()
                > MAXIMUM_BYTES
        {
            self.results.remove(0);
        }

        Ok(())
    }

    /// Reads only information already obtained in this session. This does
    /// not execute the original tool again or acquire any new resource.
    pub(crate) fn read_page(&self, action: &Value) -> Value {
        match self.page(action) {
            Ok(value) => json!({
                "action": "read_session_result",
                "success": true,
                "result": value,
            }),
            Err(error) => json!({
                "action": "read_session_result",
                "success": false,
                "error": error.to_string(),
            }),
        }
    }

    fn page(&self, action: &Value) -> io::Result<Value> {
        let id = action["result_id"]
            .as_u64()
            .ok_or_else(|| invalid_input("Missing session result identifier"))?;
        let offset = action["offset"]
            .as_u64()
            .and_then(|offset| usize::try_from(offset).ok())
            .ok_or_else(|| invalid_input("Invalid session result offset"))?;
        let (_, content, original_bytes) = self
            .retained
            .iter()
            .find(|(identifier, _, _)| *identifier == id)
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::NotFound, "Session result no longer retained")
            })?;
        if offset > content.len() || !content.is_char_boundary(offset) {
            return Err(invalid_input(
                "Offset is not a session result UTF-8 boundary",
            ));
        }

        let end = Self::boundary(content, offset.saturating_add(PAGE_BYTES));
        Ok(json!({
            "result_id": id,
            "offset": offset,
            "next_offset": (end < content.len()).then_some(end),
            "available_bytes": content.len(),
            "original_bytes": original_bytes,
            "complete": content.len() == *original_bytes,
            "content": &content[offset..end],
        }))
    }

    fn boundary(content: &str, limit: usize) -> usize {
        let mut end = limit.min(content.len());
        while !content.is_char_boundary(end) {
            end -= 1;
        }
        end
    }
}
