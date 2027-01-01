use bezotcorp_site_common::PageEditorState;
use serde_json::Value;

use crate::page_deleter::delete_page;
use crate::page_writer::save_page;
use crate::tests::support::{read_json, temporary_project_root};

fn write_content_index(project_root: &std::path::Path) {
    crate::tests::support::create_directory(project_root.join("content")).unwrap();
    crate::tests::support::write_file(
        project_root.join("content/index.json"),
        r#"{
  "sections": {
    "pages": {"status": "enabled", "indexPath": "pages/index.json", "homePageId": "home"},
    "blog": {"status": "enabled", "indexPath": "blog/index.json", "entryPageId": "blog"}
  }
}
"#,
    )
    .unwrap();
    crate::tests::support::create_directory(project_root.join("content/pages")).unwrap();
    crate::tests::support::write_file(
        project_root.join("content/pages/index.json"),
        r#"{"pageIds": []}
"#,
    )
    .unwrap();
    crate::tests::support::write_file(project_root.join("content/gone-routes.json"), "[]\n")
        .unwrap();
}

#[test]
fn deletes_a_draft_page() {
    let project_root = temporary_project_root("page_deleter_test");
    write_content_index(&project_root);

    let mut editor = PageEditorState::default();
    editor.change_id("about".to_string());
    save_page(&project_root, &editor).unwrap();

    let page_dir = project_root.join("content/pages/about");
    assert!(bezotcorp_site_filesystem::PathOperations::exists(&page_dir));

    delete_page(&project_root, "about").unwrap();

    assert!(!bezotcorp_site_filesystem::PathOperations::exists(
        &page_dir
    ));
    let index = read_json(&project_root.join("content/pages/index.json")).unwrap();
    assert!(
        index
            .get("pageIds")
            .and_then(Value::as_array)
            .unwrap()
            .is_empty()
    );

    crate::tests::support::remove_directory(project_root).unwrap();
}

#[test]
fn refuses_to_delete_the_home_page() {
    let project_root = temporary_project_root("page_deleter_test");
    write_content_index(&project_root);

    let mut editor = PageEditorState::default();
    editor.change_id("home".to_string());
    save_page(&project_root, &editor).unwrap();

    assert!(delete_page(&project_root, "home").is_err());
    assert!(bezotcorp_site_filesystem::PathOperations::exists(
        project_root.join("content/pages/home")
    ));

    crate::tests::support::remove_directory(project_root).unwrap();
}

#[test]
fn refuses_to_delete_the_blog_entry_page() {
    let project_root = temporary_project_root("page_deleter_test");
    write_content_index(&project_root);

    let mut editor = PageEditorState::default();
    editor.change_id("blog".to_string());
    save_page(&project_root, &editor).unwrap();

    assert!(delete_page(&project_root, "blog").is_err());

    crate::tests::support::remove_directory(project_root).unwrap();
}
