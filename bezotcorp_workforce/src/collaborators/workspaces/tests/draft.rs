use bezotcorp_site_common::PostEditorState;

use crate::collaborators::Draft;

#[test]
fn repeated_submission_is_idempotent() {
    let mut draft = Draft::new(PostEditorState::default());

    let url = "https://github.com/example/site/pull/42";

    draft.record_submission(url.to_string()).unwrap();
    draft.record_submission(url.to_string()).unwrap();

    assert_eq!(draft.submitted_pull_request(), Some(url));
    assert!(!draft.is_editable());
}

#[test]
fn conflicting_submission_is_rejected() {
    let mut draft = Draft::new(PostEditorState::default());

    let original = "https://github.com/example/site/pull/42";

    draft.record_submission(original.to_string()).unwrap();

    assert!(draft
        .record_submission("https://github.com/example/site/pull/43".to_string(),)
        .is_err());

    assert_eq!(draft.submitted_pull_request(), Some(original),);
}

#[test]
fn empty_submission_is_rejected() {
    let mut draft = Draft::new(PostEditorState::default());

    assert!(draft.record_submission(String::new()).is_err());
    assert!(draft.is_editable());
}
