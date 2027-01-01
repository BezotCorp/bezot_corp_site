
use bezotcorp_site_common::{Locale, PostEditorState};
use serde_json::Value;

use crate::post_deleter::delete_post;
use crate::post_writer::save_post;
use crate::tests::support::{read_json, temporary_project_root};

#[test]
fn deletes_a_draft_post_without_recording_a_gone_route() {
    let project_root = temporary_project_root("post_deleter_test");
    let blog_dir = project_root.join("content/blog");
    crate::tests::support::create_directory(&blog_dir).unwrap();
    crate::tests::support::write_file(
        blog_dir.join("index.json"),
        r#"{"status":"enabled","entryPageId":"blog","postPaths":[]}
"#,
    )
    .unwrap();
    crate::tests::support::write_file(project_root.join("content/gone-routes.json"), "[]\n").unwrap();

    let editor = PostEditorState::default();
    save_post(&project_root, &editor).unwrap();

    let post_path = project_root
        .join("content/blog/posts")
        .join(&editor.date())
        .join(format!("{}.json", editor.id()));
    assert!(bezotcorp_site_filesystem::PathOperations::exists(&post_path));

    delete_post(&project_root, &editor.id()).unwrap();

    assert!(!bezotcorp_site_filesystem::PathOperations::exists(&post_path));
    let index = read_json(&blog_dir.join("index.json")).unwrap();
    assert!(
        index
            .get("postPaths")
            .and_then(Value::as_array)
            .unwrap()
            .is_empty()
    );
    let gone = read_json(&project_root.join("content/gone-routes.json")).unwrap();
    assert!(gone.as_array().unwrap().is_empty());

    crate::tests::support::remove_directory(project_root).unwrap();
}

#[test]
fn deleting_a_published_post_records_gone_routes() {
    let project_root = temporary_project_root("post_deleter_test");
    let blog_dir = project_root.join("content/blog");
    crate::tests::support::create_directory(&blog_dir).unwrap();
    crate::tests::support::write_file(
        blog_dir.join("index.json"),
        r#"{"status":"enabled","entryPageId":"blog","postPaths":[]}
"#,
    )
    .unwrap();
    crate::tests::support::write_file(project_root.join("content/gone-routes.json"), "[]\n").unwrap();

    let mut editor = PostEditorState::default();
    editor.publish();
    save_post(&project_root, &editor).unwrap();

    delete_post(&project_root, &editor.id()).unwrap();

    let gone = read_json(&project_root.join("content/gone-routes.json")).unwrap();
    let routes = gone.as_array().unwrap();
    assert!(
        routes
            .iter()
            .any(|value| value.as_str() == Some(format!("/fr-fr/{}", editor.locale(Locale::French).slug()).as_str()))
    );
    assert!(
        routes
            .iter()
            .any(|value| value.as_str() == Some(format!("/en-us/{}", editor.locale(Locale::English).slug()).as_str()))
    );

    crate::tests::support::remove_directory(project_root).unwrap();
}

#[test]
fn deleting_an_unknown_post_fails() {
    let project_root = temporary_project_root("post_deleter_test");
    let blog_dir = project_root.join("content/blog");
    crate::tests::support::create_directory(&blog_dir).unwrap();
    crate::tests::support::write_file(
        blog_dir.join("index.json"),
        r#"{"status":"enabled","entryPageId":"blog","postPaths":[]}
"#,
    )
    .unwrap();

    assert!(delete_post(&project_root, "does-not-exist").is_err());

    crate::tests::support::remove_directory(project_root).unwrap();
}
