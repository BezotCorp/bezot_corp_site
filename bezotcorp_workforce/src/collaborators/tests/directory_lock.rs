use std::{fs, io};

use bezotcorp_site_common::new_uuid;

use crate::collaborators::DirectoryLock;

#[test]
fn rejects_concurrent_access_and_allows_reacquisition() -> io::Result<()> {
    let directory = std::env::temp_dir().join(format!("editorial-lock-{}", new_uuid()));

    fs::create_dir(&directory)?;

    let result = (|| -> io::Result<()> {
        let first = DirectoryLock::session(&directory)?;

        let error = DirectoryLock::session(&directory).expect_err("Concurrent acquisition must fail");

        assert_eq!(error.kind(), io::ErrorKind::WouldBlock,);

        drop(first);

        let second = DirectoryLock::session(&directory)?;

        drop(second);

        Ok(())
    })();

    fs::remove_dir_all(&directory)?;

    result
}
