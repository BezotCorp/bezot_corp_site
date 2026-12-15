use crate::collaborators::sessions::error_summary::ErrorSummary;

#[test]
fn keeps_relevant_diagnostics_from_large_outputs() {
    let output = format!(
        "{}\nerror[E0308]: mismatched types\n{}",
        "test example ... ok\n".repeat(1000),
        "test example ... ok\n".repeat(1000),
    );

    let result = ErrorSummary::new(&output).into_string();

    assert!(result.contains("E0308"));
    assert!(!result.contains("test example"));
    assert!(result.len() <= 2 * 1024);
}

#[test]
fn preserves_unicode_boundaries() {
    let result = ErrorSummary::new(&"é".repeat(5000)).into_string();

    assert!(result.len() <= 2 * 1024);
}

#[test]
fn keeps_short_messages_unchanged() {
    assert_eq!(ErrorSummary::new("short").into_string(), "short");
}
