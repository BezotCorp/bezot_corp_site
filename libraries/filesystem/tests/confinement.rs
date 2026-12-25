use bezotcorp_site_filesystem::{Directory, RelativePath, File};

fn path(value: &str) -> RelativePath {
    RelativePath::new(value).unwrap()
}

#[cfg(unix)]
fn create_directory_link(
    source: &std::path::Path,
    destination: &std::path::Path,
) {
    std::os::unix::fs::symlink(source, destination).unwrap();
}

#[cfg(windows)]
fn create_directory_link(
    source: &std::path::Path,
    destination: &std::path::Path,
) {
    let status = std::process::Command::new("cmd")
        .arg("/C")
        .arg("mklink")
        .arg("/J")
        .arg(destination)
        .arg(source)
        .status()
        .unwrap();

    assert!(status.success());
}

#[cfg(any(unix, windows))]
#[test]
fn rejects_operations_through_external_directory_links() {
    let temporary = tempfile::tempdir().unwrap();
    let external = tempfile::tempdir().unwrap();

    std::fs::write(external.path().join("data"), b"original").unwrap();

    create_directory_link(
        external.path(),
        &temporary.path().join("escape"),
    );

    let root = Directory::open(temporary.path()).unwrap();

    assert!(root.open_directory(&path("escape")).is_err());
    assert!(File::read(&root, &path("escape/data")).is_err());
    assert!(File::replace(&root, &path("escape/data"), b"modified").is_err());
    assert!(File::remove(&root, &path("escape/data")).is_err());
    assert!(root.create_directories(&path("escape/new")).is_err());

    File::replace(&root, &path("source"), b"source").unwrap();

    assert!(
        File::copy_new(&root, &path("source"), &root, &path("escape/new"))
            .is_err()
    );

    assert_eq!(
        std::fs::read(external.path().join("data")).unwrap(),
        b"original",
    );

    assert!(!external.path().join("new").exists());
}

#[cfg(windows)]
#[test]
fn rejects_windows_absolute_and_drive_relative_paths() {
    for value in [
        r"C:\outside",
        r"C:outside",
        r"\\server\share",
        r"\\?\C:\outside",
        r"\outside",
        r"nested\..\outside",
    ] {
        assert!(RelativePath::new(value).is_err(), "{value}");
    }
}
