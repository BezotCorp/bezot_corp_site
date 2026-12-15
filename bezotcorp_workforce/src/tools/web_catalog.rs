use serde_json::{Value, json};

pub(crate) fn web_catalog() -> Value {
    json!([
        {
            "type": "search_web",
            "query": "search query"
        },
        {
            "type": "read_web_page",
            "url": "https://example.com/page"
        }
    ])
}
