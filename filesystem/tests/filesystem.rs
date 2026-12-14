use bezotcorp_site_filesystem::{
    Directory, RelativePath, Sha256Digest, WriteOutcome,
};

fn path(value: &str) -> RelativePath {
    RelativePath::new(value).unwrap()
}

#[test]
fn rejects_paths_outside_root() {
    assert!(RelativePath::new("").is_err());
    assert!(RelativePath::new("../outside").is_err());
    assert!(RelativePath::new("nested/../../outside").is_err());
    assert!(RelativePath::new("/outside").is_err());
}

#[test]
fn replaces_and_preserves_unchanged_files() {
    let temporary = tempfile::tempdir().unwrap();
    let root = Directory::open(temporary.path()).unwrap();
    let target = path("data");

    assert_eq!(
        root.replace_if_changed(&target, b"first").unwrap(),
        WriteOutcome::Written,
    );

    assert_eq!(
        root.replace_if_changed(&target, b"first").unwrap(),
        WriteOutcome::Unchanged,
    );

    assert_eq!(
        root.replace_if_changed(&target, b"second").unwrap(),
        WriteOutcome::Written,
    );

    assert_eq!(root.read(&target).unwrap(), b"second");
}

#[test]
fn copy_does_not_overwrite_existing_file() {
    let temporary = tempfile::tempdir().unwrap();
    let root = Directory::open(temporary.path()).unwrap();

    root.replace(&path("source"), b"source").unwrap();
    root.replace(&path("target"), b"target").unwrap();

    assert!(
        root.copy_new(&path("source"), &root, &path("target"))
            .is_err()
    );

    assert_eq!(root.read(&path("target")).unwrap(), b"target");
}

#[test]
fn hashes_file_contents() {
    let temporary = tempfile::tempdir().unwrap();
    let root = Directory::open(temporary.path()).unwrap();
    let target = path("data");

    root.replace(&target, b"abc").unwrap();

    assert_eq!(
        root.sha256(&target).unwrap(),
        Sha256Digest::from_bytes(b"abc"),
    );

    assert_eq!(
        root.sha256(&target).unwrap().to_string(),
        concat!(
            "ba7816bf8f01cfea414140de5dae2223",
            "b00361a396177a9cb410ff61f20015ad"
        ),
    );
}

#[test]
fn persistence_round_trips() {
    let temporary = tempfile::tempdir().unwrap();
    let root = Directory::open(temporary.path()).unwrap();
    let value = vec![1_u32, 2, 3];

    root.write_json(&path("data.json"), &value).unwrap();
    root.write_ron(&path("data.ron"), &value).unwrap();
    root.write_binary(&path("data.bin"), &value).unwrap();

    assert_eq!(
        root.read_json::<Vec<u32>>(&path("data.json")).unwrap(),
        value,
    );

    assert_eq!(
        root.read_ron::<Vec<u32>>(&path("data.ron")).unwrap(),
        value,
    );

    assert_eq!(
        root.read_binary::<Vec<u32>>(&path("data.bin")).unwrap(),
        value,
    );
}

#[test]
fn rejects_trailing_binary_data() {
    let temporary = tempfile::tempdir().unwrap();
    let root = Directory::open(temporary.path()).unwrap();
    let target = path("data.bin");

    root.write_binary(&target, &42_u32).unwrap();

    let mut bytes = root.read(&target).unwrap();
    bytes.push(0);

    root.replace(&target, &bytes).unwrap();

    assert!(root.read_binary::<u32>(&target).is_err());
}

#[test]
fn traverses_and_copies_selected_files() {
    let source = tempfile::tempdir().unwrap();
    let destination = tempfile::tempdir().unwrap();

    let source = Directory::open(source.path()).unwrap();
    let destination = Directory::open(destination.path()).unwrap();

    source.create_directories(&path("nested")).unwrap();
    source.replace(&path("nested/data"), b"data").unwrap();
    source.replace(&path("excluded"), b"excluded").unwrap();

    source.copy_files_to(&destination, |entry| {
        entry != &path("excluded")
    }).unwrap();

    assert_eq!(
        destination.files(|_| true).unwrap(),
        vec![path("nested/data")],
    );

    assert_eq!(
        destination.read(&path("nested/data")).unwrap(),
        b"data",
    );
}

#[cfg(unix)]
#[test]
fn refuses_external_symbolic_link_access() {
    use std::os::unix::fs::symlink;

    let temporary = tempfile::tempdir().unwrap();
    let external = tempfile::tempdir().unwrap();

    std::fs::write(external.path().join("data"), b"external")
        .unwrap();

    symlink(external.path(), temporary.path().join("escape"))
        .unwrap();

    let root = Directory::open(temporary.path()).unwrap();

    assert!(root.read(&path("escape/data")).is_err());
    assert!(root.replace(&path("escape/data"), b"changed").is_err());

    assert_eq!(
        std::fs::read(external.path().join("data")).unwrap(),
        b"external",
    );
}
