use bezotcorp_site_common::Locale;

use crate::post_reader::load_post_editor;
use crate::tests::support::temporary_project_root;

#[test]
fn loads_existing_post_into_editor_state() {
    let project_root = temporary_project_root("post_reader_test");
    let blog_dir = project_root.join("content/blog");
    let post_dir = blog_dir.join("posts/2026-09-14");
    crate::tests::support::create_directory(&post_dir).unwrap();
    crate::tests::support::write_file(
        blog_dir.join("index.json"),
        r#"{
  "status": "enabled",
  "entryPageId": "blog",
  "postPaths": ["posts/2026-09-14/sample-post.json"]
}
"#,
    )
    .unwrap();
    crate::tests::support::write_file(
        post_dir.join("sample-post.json"),
        r#"{
  "id": "sample-post",
  "type": "editorial",
  "status": "draft",
  "author": "BezotCorp",
  "publishedAt": "2026-09-14",
  "updatedAt": "2026-09-14",
  "locales": {
    "fr-fr": {
      "slug": "blog/article-exemple",
      "seo": {
        "title": "Article exemple",
        "description": "Description FR",
        "ogImage": "/og/article-exemple.png"
      },
      "blocks": [
        {
          "type": "paragraph",
          "props": {
            "text": "Paragraphe FR un"
          }
        },
        {
          "type": "paragraph",
          "props": {
            "text": "Paragraphe FR deux"
          }
        }
      ]
    },
    "en-us": {
      "slug": "blog/sample-post",
      "seo": {
        "title": "Sample post",
        "description": "Description EN"
      },
      "blocks": [
        {
          "type": "paragraph",
          "props": {
            "text": "English paragraph"
          }
        }
      ]
    }
  }
}
"#,
    )
    .unwrap();

    let editor = load_post_editor(&project_root, "sample-post").unwrap();

    assert_eq!(editor.id(), "sample-post");
    assert_eq!(editor.locale(Locale::French).title(), "Article exemple");
    assert_eq!(
        editor.locale(Locale::French).og_image(),
        "/og/article-exemple.png"
    );
    assert_eq!(
        editor.locale(Locale::French).paragraphs(),
        vec![
            "Paragraphe FR un".to_string(),
            "Paragraphe FR deux".to_string()
        ]
    );
    assert_eq!(editor.locale(Locale::English).title(), "Sample post");
    assert_eq!(
        editor.locale(Locale::English).paragraphs(),
        vec!["English paragraph".to_string()]
    );

    crate::tests::support::remove_directory(project_root).unwrap();
}
