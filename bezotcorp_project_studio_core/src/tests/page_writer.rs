use bezotcorp_site_common::{Locale, PageEditorState, PageField};
use serde_json::Value;

use crate::page_writer::save_page;
use crate::tests::support::{read_json, temporary_project_root};

#[test]
fn saves_page_and_registers_it_in_pages_index() {
    let project_root = temporary_project_root("page_writer_test");
    crate::tests::support::create_directory(project_root.join("content/pages")).unwrap();
    crate::tests::support::write_file(
        project_root.join("content/pages/index.json"),
        r#"{"pageIds": []}
"#,
    )
    .unwrap();

    let mut editor = PageEditorState::default();
    editor.change_id("about".to_string());
    editor.change_field(Locale::French, PageField::Slug, "a-propos".to_string());
    editor.change_field(Locale::English, PageField::Slug, "about".to_string());

    save_page(&project_root, &editor).unwrap();

    let page_dir = project_root.join("content/pages/about");
    assert!(bezotcorp_site_filesystem::PathOperations::exists(
        page_dir.join("index.json")
    ));
    assert!(bezotcorp_site_filesystem::PathOperations::exists(
        page_dir.join("fr-fr.json")
    ));
    assert!(bezotcorp_site_filesystem::PathOperations::exists(
        page_dir.join("en-us.json")
    ));

    let index = read_json(&project_root.join("content/pages/index.json")).unwrap();
    let page_ids = index.get("pageIds").and_then(Value::as_array).unwrap();
    assert_eq!(page_ids.first().and_then(Value::as_str), Some("about"));

    let fr_content = read_json(&page_dir.join("fr-fr.json")).unwrap();
    assert_eq!(
        fr_content.get("slug").and_then(Value::as_str),
        Some("a-propos")
    );

    crate::tests::support::remove_directory(project_root).unwrap();
}

#[test]
fn rejects_a_page_with_no_blocks() {
    let project_root = temporary_project_root("page_writer_test");
    crate::tests::support::create_directory(project_root.join("content/pages")).unwrap();
    crate::tests::support::write_file(
        project_root.join("content/pages/index.json"),
        r#"{"pageIds": []}
"#,
    )
    .unwrap();

    let mut editor = PageEditorState::default();
    editor.change_id("empty-page".to_string());
    editor.remove_block(Locale::French, 0);

    assert!(save_page(&project_root, &editor).is_err());

    crate::tests::support::remove_directory(project_root).unwrap();
}

#[test]
fn rejects_an_invalid_page_id() {
    let project_root = temporary_project_root("page_writer_test");
    crate::tests::support::create_directory(project_root.join("content/pages")).unwrap();
    crate::tests::support::write_file(
        project_root.join("content/pages/index.json"),
        r#"{"pageIds": []}
"#,
    )
    .unwrap();

    let mut editor = PageEditorState::default();
    editor.change_id("Invalid Id!".to_string());

    assert!(save_page(&project_root, &editor).is_err());

    crate::tests::support::remove_directory(project_root).unwrap();
}
