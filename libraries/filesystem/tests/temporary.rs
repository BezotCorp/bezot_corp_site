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


#[test]
fn concurrent_creation_and_cleanup_preserve_active_directories() {
    use std::{thread, time::{Duration, Instant}};

    const PREFIX_ENV: &str = "FILESYSTEM_TEST_CONCURRENT_PREFIX";
    const READY_ENV: &str = "FILESYSTEM_TEST_CONCURRENT_READY";
    const STOP_ENV: &str = "FILESYSTEM_TEST_CONCURRENT_STOP";
    const PROGRESS_ENV: &str = "FILESYSTEM_TEST_CONCURRENT_PROGRESS";

    if let Some(prefix) = env::var_os(PREFIX_ENV) {
        let prefix = prefix.to_str().unwrap();
        let ready = PathBuf::from(env::var_os(READY_ENV).unwrap());
        let stop = PathBuf::from(env::var_os(STOP_ENV).unwrap());
        let progress = PathBuf::from(env::var_os(PROGRESS_ENV).unwrap());

        let temporary = TemporaryDirectory::create(prefix).unwrap();

        let target =
            bezotcorp_site_filesystem::RelativePath::new("data").unwrap();

        File::replace(temporary.directory(), &target, b"content").unwrap();

        fs::write(&ready, b"ready").unwrap();

        let mut iterations = 0_u64;

        let deadline = Instant::now() + Duration::from_secs(60);

        while !stop.exists() {
            assert!(Instant::now() < deadline);

            assert_eq!(
                File::read(temporary.directory(), &target).unwrap(),
                b"content",
            );

            let additional = TemporaryDirectory::create(prefix).unwrap();

            File::replace(
                additional.directory(),
                &target,
                b"additional",
            ).unwrap();

            assert_eq!(
                File::read(additional.directory(), &target).unwrap(),
                b"additional",
            );

            drop(additional);

            iterations += 1;

            fs::write(&progress, iterations.to_string()).unwrap();

            thread::sleep(Duration::from_millis(5));
        }

        return;
    }

    let control = tempfile::tempdir().unwrap();
    let ready = control.path().join("ready");
    let stop = control.path().join("stop");
    let progress = control.path().join("progress");

    let prefix = format!(
        "bezotcorp_fs_test_concurrent_{}_",
        std::process::id(),
    );

    let mut child = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "concurrent_creation_and_cleanup_preserve_active_directories",
            "--nocapture",
        ])
        .env(PREFIX_ENV, &prefix)
        .env(READY_ENV, &ready)
        .env(STOP_ENV, &stop)
        .env(PROGRESS_ENV, &progress)
        .spawn()
        .unwrap();

    let result = std::panic::catch_unwind(|| {
        let deadline = Instant::now() + Duration::from_secs(30);

        while !ready.exists() {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(10));
        }

        let deadline = Instant::now() + Duration::from_secs(30);

        loop {
            assert!(Instant::now() < deadline);

            assert_eq!(
                TemporaryDirectory::remove_abandoned(&prefix).unwrap(),
                0,
            );

            let iterations = fs::read_to_string(&progress)
                .ok()
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or_default();

            if iterations >= 64 {
                break;
            }

            thread::sleep(Duration::from_millis(5));
        }
    });

    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
        std::panic::resume_unwind(result.unwrap_err());
    }

    fs::write(stop, b"stop").unwrap();

    assert!(child.wait().unwrap().success());

    assert_eq!(
        TemporaryDirectory::remove_abandoned(&prefix).unwrap(),
        0,
    );
}

#[test]
fn cleanup_preserves_directories_without_an_owner_marker() {
    let directory = tempfile::Builder::new()
        .prefix("bezotcorp_fs_test_unmarked_")
        .tempdir()
        .unwrap();

    let prefix = directory.path().file_name().unwrap().to_str().unwrap();

    assert_eq!(TemporaryDirectory::remove_abandoned(prefix).unwrap(), 0);
    assert!(directory.path().is_dir());
}

#[test]
fn removes_only_abandoned_directories_after_owner_is_killed() {
    use std::{
        thread,
        time::{Duration, Instant},
    };

    const PREFIX_ENV: &str = "FILESYSTEM_TEST_KILLED_PREFIX";
    const REPORT_ENV: &str = "FILESYSTEM_TEST_KILLED_REPORT";

    let target =
        bezotcorp_site_filesystem::RelativePath::new("data").unwrap();

    if let Some(prefix) = env::var_os(PREFIX_ENV) {
        let prefix = prefix.to_str().unwrap();
        let report = PathBuf::from(env::var_os(REPORT_ENV).unwrap());

        let temporary = TemporaryDirectory::create(prefix).unwrap();

        File::replace(
            temporary.directory(),
            &target,
            b"child content",
        ).unwrap();

        fs::write(
            report,
            temporary.path().to_str().unwrap(),
        ).unwrap();

        loop {
            thread::sleep(Duration::from_secs(1));
        }
    }

    let control = tempfile::tempdir().unwrap();
    let report = control.path().join("owner");

    let prefix = format!(
        "bezotcorp_fs_test_killed_{}_",
        control.path().file_name().unwrap().to_str().unwrap(),
    );

    let active = TemporaryDirectory::create(&prefix).unwrap();

    File::replace(
        active.directory(),
        &target,
        b"active content",
    ).unwrap();

    let mut child = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "removes_only_abandoned_directories_after_owner_is_killed",
            "--nocapture",
        ])
        .env(PREFIX_ENV, &prefix)
        .env(REPORT_ENV, &report)
        .spawn()
        .unwrap();

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let deadline = Instant::now() + Duration::from_secs(30);

        let abandoned = loop {
            assert!(Instant::now() < deadline);
            assert!(child.try_wait().unwrap().is_none());

            if let Ok(value) = fs::read_to_string(&report) {
                let path = PathBuf::from(value);

                if fs::read(path.join("data")).ok().as_deref()
                    == Some(b"child content".as_slice())
                {
                    break path;
                }
            }

            thread::sleep(Duration::from_millis(10));
        };

        assert_eq!(
            TemporaryDirectory::remove_abandoned(&prefix).unwrap(),
            0,
        );

        assert!(abandoned.is_dir());

        assert_eq!(
            File::read(active.directory(), &target).unwrap(),
            b"active content",
        );

        abandoned
    }));

    let _ = child.kill();
    let status = child.wait().unwrap();

    let abandoned = match result {
        Ok(path) => path,
        Err(error) => std::panic::resume_unwind(error),
    };

    assert!(!status.success());
    assert!(abandoned.is_dir());

    assert_eq!(
        TemporaryDirectory::remove_abandoned(&prefix).unwrap(),
        1,
    );

    assert!(!abandoned.exists());

    assert_eq!(
        File::read(active.directory(), &target).unwrap(),
        b"active content",
    );

    assert_eq!(
        TemporaryDirectory::remove_abandoned(&prefix).unwrap(),
        0,
    );
}
