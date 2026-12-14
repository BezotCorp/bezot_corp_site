#[cfg(unix)]
#[test]
fn replacement_preserves_existing_permissions() {
    use std::os::unix::fs::PermissionsExt;

    use bezotcorp_site_filesystem::{Directory, RelativePath};

    let temporary = tempfile::tempdir().unwrap();
    let root = Directory::open(temporary.path()).unwrap();
    let target = RelativePath::new("data").unwrap();
    let absolute = temporary.path().join("data");

    root.replace(&target, b"original").unwrap();

    std::fs::set_permissions(
        &absolute,
        std::fs::Permissions::from_mode(0o640),
    )
    .unwrap();

    root.replace(&target, b"updated").unwrap();

    assert_eq!(
        std::fs::metadata(&absolute)
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o640,
    );
}
