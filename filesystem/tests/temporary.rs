use bezotcorp_site_filesystem::File;
use std::{env, fs, path::PathBuf, process::Command};

use bezotcorp_site_filesystem::{Error, TemporaryDirectory};

const CHILD_OUTPUT: &str = "FILESYSTEM_TEST_CHILD_OUTPUT";
const CHILD_PREFIX: &str = "bezotcorp_fs_test_abandoned_";

#[test]
fn creates_a_usable_directory_removed_on_drop() {
    let path: PathBuf;

    {
        let temporary =
            TemporaryDirectory::create("bezotcorp_fs_test_drop_").unwrap();

        path = temporary.path().to_path_buf();

        assert!(path.is_dir());
        assert!(path.starts_with(env::temp_dir()));
        assert!(
            File::replace(
                temporary.directory(),
                    &bezotcorp_site_filesystem::RelativePath::new("data")
                        .unwrap(),
                    b"content",
                )
                .is_ok()
        );
    }

    assert!(!path.exists());
}

#[test]
fn rejects_prefixes_that_are_not_a_single_component() {
    for prefix in ["", "a/b", "../escape", "/absolute"] {
        assert!(matches!(
            TemporaryDirectory::create(prefix),
            Err(Error::InvalidPath(_)),
        ));
    }
}

#[test]
fn never_removes_the_directory_of_an_active_owner() {
    let prefix = "bezotcorp_fs_test_active_";
    let active = TemporaryDirectory::create(prefix).unwrap();

    assert_eq!(TemporaryDirectory::remove_abandoned(prefix).unwrap(), 0);
    assert!(active.path().is_dir());
}

#[test]
fn removes_the_directory_of_a_terminated_owner() {
    // Child mode: create a directory, report it, then terminate without
    // running destructors, as a killed instance would.
    if let Some(output) = env::var_os(CHILD_OUTPUT) {
        let temporary = TemporaryDirectory::create(CHILD_PREFIX).unwrap();

        fs::write(output, temporary.path().to_string_lossy().as_bytes())
            .unwrap();

        std::process::exit(0);
    }

    let report = tempfile::NamedTempFile::new().unwrap();

    let status = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "removes_the_directory_of_a_terminated_owner",
            "--nocapture",
        ])
        .env(CHILD_OUTPUT, report.path())
        .status()
        .unwrap();

    assert!(status.success());

    let abandoned =
        PathBuf::from(fs::read_to_string(report.path()).unwrap());

    assert!(abandoned.is_dir());

    assert!(TemporaryDirectory::remove_abandoned(CHILD_PREFIX).unwrap() >= 1);
    assert!(!abandoned.exists());
}
