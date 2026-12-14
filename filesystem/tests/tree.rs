use bezotcorp_site_filesystem::{Directory, JsonIndentation, RelativePath, UnsupportedEntryPolicy, Json, File};

fn path(value: &str) -> RelativePath {
    RelativePath::new(value).unwrap()
}

#[test]
fn copies_a_tree_with_its_empty_directories() {
    let source = tempfile::tempdir().unwrap();
    let target = tempfile::tempdir().unwrap();
    let source_root = Directory::open(source.path()).unwrap();
    let target_root = Directory::open(target.path()).unwrap();

    source_root.create_directories(&path("empty/nested")).unwrap();
    source_root.create_directories(&path("full")).unwrap();
    File::replace(&source_root, &path("full/data"), b"data").unwrap();

    source_root
        .copy_tree_to(
            &target_root,
            |_| true,
            UnsupportedEntryPolicy::Reject,
        )
        .unwrap();

    assert!(target.path().join("empty/nested").is_dir());
    assert_eq!(File::read(&target_root, &path("full/data")).unwrap(), b"data");
}

#[test]
fn excluded_directories_are_not_created_or_entered() {
    let source = tempfile::tempdir().unwrap();
    let target = tempfile::tempdir().unwrap();
    let source_root = Directory::open(source.path()).unwrap();
    let target_root = Directory::open(target.path()).unwrap();

    source_root.create_directories(&path("kept")).unwrap();
    source_root.create_directories(&path("kept/skipped")).unwrap();
    File::replace(&source_root, &path("kept/skipped/data"), b"x").unwrap();
    File::replace(&source_root, &path("kept/data"), b"y").unwrap();

    source_root
        .copy_tree_to(
            &target_root,
            |candidate| candidate.file_name() != "skipped",
            UnsupportedEntryPolicy::Reject,
        )
        .unwrap();

    assert!(target.path().join("kept/data").is_file());
    assert!(!target.path().join("kept/skipped").exists());
}

#[test]
fn copying_never_overwrites_existing_files() {
    let source = tempfile::tempdir().unwrap();
    let target = tempfile::tempdir().unwrap();
    let source_root = Directory::open(source.path()).unwrap();
    let target_root = Directory::open(target.path()).unwrap();

    File::replace(&source_root, &path("data"), b"new").unwrap();
    File::replace(&target_root, &path("data"), b"old").unwrap();

    assert!(
        source_root
            .copy_tree_to(
                &target_root,
                |_| true,
                UnsupportedEntryPolicy::Reject,
            )
            .is_err()
    );

    assert_eq!(File::read(&target_root, &path("data")).unwrap(), b"old");
}

#[cfg(unix)]
#[test]
fn skipping_policy_ignores_symbolic_links_while_copying() {
    let source = tempfile::tempdir().unwrap();
    let target = tempfile::tempdir().unwrap();
    let source_root = Directory::open(source.path()).unwrap();
    let target_root = Directory::open(target.path()).unwrap();

    File::replace(&source_root, &path("data"), b"data").unwrap();
    std::os::unix::fs::symlink("data", source.path().join("link")).unwrap();

    assert!(
        source_root
            .copy_tree_to(
                &target_root,
                |_| true,
                UnsupportedEntryPolicy::Reject,
            )
            .is_err()
    );

    let clean = tempfile::tempdir().unwrap();
    let clean_root = Directory::open(clean.path()).unwrap();

    source_root
        .copy_tree_to(&clean_root, |_| true, UnsupportedEntryPolicy::Skip)
        .unwrap();

    assert!(clean.path().join("data").is_file());
    assert!(!clean.path().join("link").exists());
}

#[test]
fn writes_json_with_the_requested_indentation() {
    let temporary = tempfile::tempdir().unwrap();
    let root = Directory::open(temporary.path()).unwrap();
    let value = serde_json::json!({ "b": [1], "a": 2 });

    Json::write(&root, &path("spaces.json"), &value).unwrap();
    Json::write_indented(&root, &path("tabs.json"), &value, JsonIndentation::Tab)
        .unwrap();

    assert_eq!(
        File::read_string(&root, &path("spaces.json")).unwrap(),
        "{\n  \"b\": [\n    1\n  ],\n  \"a\": 2\n}\n",
    );
    assert_eq!(
        File::read_string(&root, &path("tabs.json")).unwrap(),
        "{\n\t\"b\": [\n\t\t1\n\t],\n\t\"a\": 2\n}\n",
    );
}
