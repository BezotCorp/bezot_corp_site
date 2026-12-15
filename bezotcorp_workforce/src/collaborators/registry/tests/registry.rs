use std::{fs, io};

use bezotcorp_site_common::new_uuid;

use crate::collaborators::registry::Registry;

#[test]
fn registration_preserves_existing_identifier() -> io::Result<()> {
    let root = std::env::temp_dir().join(format!("workforce-registry-{}", new_uuid()));

    let result = (|| -> io::Result<()> {
        let registry = Registry::open(&root)?;

        let first = registry.register("editor")?;
        let second = registry.register("editor")?;

        assert_eq!(first, second);

        let reopened = Registry::open(&root)?;

        assert_eq!(reopened.register("editor")?, first,);

        assert_eq!(reopened.list()?["count"], 1);

        Ok(())
    })();

    fs::remove_dir_all(&root)?;

    result
}

#[test]
fn collaborators_have_distinct_directories() -> io::Result<()> {
    let root = std::env::temp_dir().join(format!("workforce-registry-{}", new_uuid()));

    let result = (|| -> io::Result<()> {
        let registry = Registry::open(&root)?;

        let first = registry.register("editor")?;
        let second = registry.register("translator")?;

        assert_ne!(first, second);

        assert_ne!(
            registry.directory("editor")?,
            registry.directory("translator")?,
        );

        Ok(())
    })();

    fs::remove_dir_all(&root)?;

    result
}

#[test]
fn invalid_collaborator_keys_are_rejected() -> io::Result<()> {
    let root = std::env::temp_dir().join(format!("workforce-registry-{}", new_uuid()));

    let result = (|| -> io::Result<()> {
        let registry = Registry::open(&root)?;

        for key in ["", "../editor", "/editor", "a/b"] {
            assert!(registry.register(key).is_err());
        }

        Ok(())
    })();

    fs::remove_dir_all(&root)?;

    result
}
