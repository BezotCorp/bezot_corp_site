use std::io;

use serde_json::json;

use crate::collaborators::sessions::result_history::ResultHistory;

#[test]
fn history_has_a_global_size_limit() -> io::Result<()> {
    let mut history = ResultHistory::default();

    for index in 0..20 {
        history.remember(json!({
            "index": index,
            "result": "a".repeat(3000),
        }))?;
    }

    let serialized = serde_json::to_value(&history).map_err(io::Error::other)?;
    let results = serialized
        .as_array()
        .expect("history serializes as an array");

    assert!(
        serde_json::to_vec(&serialized)
            .map_err(io::Error::other)?
            .len()
            <= 8 * 1024
    );
    assert_eq!(results.last().expect("history is not empty")["index"], 19);

    Ok(())
}
