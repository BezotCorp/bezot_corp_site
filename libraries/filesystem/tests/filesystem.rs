use bezotcorp_site_filesystem::{Directory, RelativePath, Sha256Digest, WriteOutcome, Binary, File, Json, Ron};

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
        File::replace_if_changed(&root, &target, b"first").unwrap(),
        WriteOutcome::Written,
    );

    assert_eq!(
        File::replace_if_changed(&root, &target, b"first").unwrap(),
        WriteOutcome::Unchanged,
    );

    assert_eq!(
        File::replace_if_changed(&root, &target, b"second").unwrap(),
        WriteOutcome::Written,
    );

    assert_eq!(File::read(&root, &target).unwrap(), b"second");
}

#[test]
fn copy_does_not_overwrite_existing_file() {
    let temporary = tempfile::tempdir().unwrap();
    let root = Directory::open(temporary.path()).unwrap();

    File::replace(&root, &path("source"), b"source").unwrap();
    File::replace(&root, &path("target"), b"target").unwrap();

    assert!(
        File::copy_new(&root, &path("source"), &root, &path("target"))
            .is_err()
    );

    assert_eq!(File::read(&root, &path("target")).unwrap(), b"target");
}

#[test]
fn hashes_file_contents() {
    let temporary = tempfile::tempdir().unwrap();
    let root = Directory::open(temporary.path()).unwrap();
    let target = path("data");

    File::replace(&root, &target, b"abc").unwrap();

    assert_eq!(
        Sha256Digest::from_file(&root, &target).unwrap(),
        Sha256Digest::from_bytes(b"abc"),
    );

    assert_eq!(
        Sha256Digest::from_file(&root, &target).unwrap().to_string(),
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

    Json::write(&root, &path("data.json"), &value).unwrap();
    Ron::write(&root, &path("data.ron"), &value).unwrap();
    Binary::write(&root, &path("data.bin"), &value).unwrap();

    assert_eq!(
        Json::read::<Vec<u32>>(&root, &path("data.json")).unwrap(),
        value,
    );

    assert_eq!(
        Ron::read::<Vec<u32>>(&root, &path("data.ron")).unwrap(),
        value,
    );

    assert_eq!(
        Binary::read::<Vec<u32>>(&root, &path("data.bin")).unwrap(),
        value,
    );
}

#[test]
fn rejects_trailing_binary_data() {
    let temporary = tempfile::tempdir().unwrap();
    let root = Directory::open(temporary.path()).unwrap();
    let target = path("data.bin");

    Binary::write(&root, &target, &42_u32).unwrap();

    let mut bytes = File::read(&root, &target).unwrap();
    bytes.push(0);

    File::replace(&root, &target, &bytes).unwrap();

    assert!(Binary::read::<u32>(&root, &target).is_err());
}

#[test]
fn traverses_and_copies_selected_files() {
    let source = tempfile::tempdir().unwrap();
    let destination = tempfile::tempdir().unwrap();

    let source = Directory::open(source.path()).unwrap();
    let destination = Directory::open(destination.path()).unwrap();

    source.create_directories(&path("nested")).unwrap();
    File::replace(&source, &path("nested/data"), b"data").unwrap();
    File::replace(&source, &path("excluded"), b"excluded").unwrap();

    source.copy_files_to(&destination, |entry| {
        entry != &path("excluded")
    }).unwrap();

    assert_eq!(
        destination.files(|_| true).unwrap(),
        vec![path("nested/data")],
    );

    assert_eq!(
        File::read(&destination, &path("nested/data")).unwrap(),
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

    assert!(File::read(&root, &path("escape/data")).is_err());
    assert!(File::replace(&root, &path("escape/data"), b"changed").is_err());

    assert_eq!(
        std::fs::read(external.path().join("data")).unwrap(),
        b"external",
    );
}
