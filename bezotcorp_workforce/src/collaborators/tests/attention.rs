use std::{fs, io};

use bezotcorp_site_common::new_uuid;

use crate::collaborators::Attention;

#[test]
fn acknowledgement_does_not_consume_newer_events() -> io::Result<()> {
    let root = std::env::temp_dir().join(format!("workforce-attention-{}", new_uuid()));

    fs::create_dir_all(&root)?;

    let result = (|| -> io::Result<()> {
        Attention::notify(&root, "message", "first")?;
        let checkpoint = Attention::checkpoint(&root)?;
        Attention::notify(&root, "message", "second")?;
        Attention::acknowledge_through(&root, checkpoint)?;

        assert!(Attention::has_pending(&root)?);

        let latest = Attention::checkpoint(&root)?;
        Attention::acknowledge_through(&root, latest)?;

        assert!(!Attention::has_pending(&root)?);

        Ok(())
    })();

    fs::remove_dir_all(&root)?;
    result
}
