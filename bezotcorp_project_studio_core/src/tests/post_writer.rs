use bezotcorp_site_common::{Locale, PostEditorState, PostField};
use serde_json::Value;

use crate::post_writer::save_post;
use crate::tests::support::{read_json, temporary_project_root};

#[test]
fn saves_post_and_registers_it_in_blog_index() {
    let project_root = temporary_project_root("post_writer_test");
    let blog_dir = project_root.join("content/blog");
    crate::tests::support::create_directory(&blog_dir).unwrap();
    crate::tests::support::write_file(
        blog_dir.join("index.json"),
        r#"{
  "status": "enabled",
  "entryPageId": "blog",
  "postPaths": []
}
"#,
    )
    .unwrap();

    let editor = PostEditorState::default();

    save_post(&project_root, &editor).unwrap();

    let post_path = project_root
        .join("content/blog/posts")
        .join(editor.date())
        .join(format!("{}.json", editor.id()));
    assert!(bezotcorp_site_filesystem::PathOperations::exists(
        &post_path
    ));

    let index = read_json(&blog_dir.join("index.json")).unwrap();
    let post_paths = index.get("postPaths").and_then(Value::as_array).unwrap();
    let expected_path = format!("posts/{}/{}.json", editor.date(), editor.id());
    assert_eq!(
        post_paths.first().and_then(Value::as_str),
        Some(expected_path.as_str())
    );

    crate::tests::support::remove_directory(project_root).unwrap();
}

#[test]
fn saves_every_paragraph_as_its_own_block() {
    let project_root = temporary_project_root("post_writer_test");
    let blog_dir = project_root.join("content/blog");
    crate::tests::support::create_directory(&blog_dir).unwrap();
    crate::tests::support::write_file(
        blog_dir.join("index.json"),
        r#"{
  "status": "enabled",
  "entryPageId": "blog",
  "postPaths": []
}
"#,
    )
    .unwrap();

    let mut editor = PostEditorState::default();
    let french = editor.locale(Locale::French);
    let (title, slug, description) = (
        french.title().to_string(),
        french.slug().to_string(),
        french.description().to_string(),
    );
    editor.rewrite(
        Locale::French,
        title,
        slug,
        description,
        vec![
            "Premier paragraphe.".to_string(),
            "Deuxième paragraphe.".to_string(),
            "Troisième paragraphe.".to_string(),
        ],
    );

    save_post(&project_root, &editor).unwrap();

    let post_path = project_root
        .join("content/blog/posts")
        .join(editor.date())
        .join(format!("{}.json", editor.id()));
    let document = read_json(&post_path).unwrap();
    let fr_blocks = document
        .get("locales")
        .and_then(|locales| locales.get("fr-fr"))
        .and_then(|locale| locale.get("blocks"))
        .and_then(Value::as_array)
        .unwrap();
    let paragraph_texts = fr_blocks
        .iter()
        .filter(|block| block.get("type").and_then(Value::as_str) == Some("paragraph"))
        .filter_map(|block| block.get("props")?.get("text")?.as_str())
        .collect::<Vec<_>>();

    assert_eq!(
        paragraph_texts,
        vec![
            "Premier paragraphe.",
            "Deuxième paragraphe.",
            "Troisième paragraphe."
        ]
    );

    crate::tests::support::remove_directory(project_root).unwrap();
}

#[test]
fn falls_back_to_the_default_og_image_when_none_is_set() {
    let project_root = temporary_project_root("post_writer_test");
    let blog_dir = project_root.join("content/blog");
    crate::tests::support::create_directory(&blog_dir).unwrap();
    crate::tests::support::write_file(
        blog_dir.join("index.json"),
        r#"{
  "status": "enabled",
  "entryPageId": "blog",
  "postPaths": []
}
"#,
    )
    .unwrap();

    let mut editor = PostEditorState::default();
    editor.change_field(
        Locale::French,
        PostField::OgImage,
        "/og/custom.png".to_string(),
    );
    editor.change_field(Locale::English, PostField::OgImage, String::new());

    save_post(&project_root, &editor).unwrap();

    let post_path = project_root
        .join("content/blog/posts")
        .join(editor.date())
        .join(format!("{}.json", editor.id()));
    let document = read_json(&post_path).unwrap();
    let og_image = |locale: &str| {
        document
            .get("locales")
            .and_then(|locales| locales.get(locale))
            .and_then(|locale| locale.get("seo"))
            .and_then(|seo| seo.get("ogImage"))
            .and_then(Value::as_str)
            .unwrap()
            .to_string()
    };

    assert_eq!(og_image("fr-fr"), "/og/custom.png");
    assert_eq!(og_image("en-us"), "/og/bezotcorp-default.png");

    crate::tests::support::remove_directory(project_root).unwrap();
}

#[test]
fn rejects_a_post_with_no_paragraphs() {
    let project_root = temporary_project_root("post_writer_test");
    let blog_dir = project_root.join("content/blog");
    crate::tests::support::create_directory(&blog_dir).unwrap();
    crate::tests::support::write_file(
        blog_dir.join("index.json"),
        r#"{
  "status": "enabled",
  "entryPageId": "blog",
  "postPaths": []
}
"#,
    )
    .unwrap();

    let mut editor = PostEditorState::default();
    editor.remove_paragraph(Locale::French, 0);

    assert!(save_post(&project_root, &editor).is_err());

    crate::tests::support::remove_directory(project_root).unwrap();
}
