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


#[test]
fn collaborator_kind_is_persisted() {
    use crate::collaborators::{Registry};
use crate::graphs::nodes::entities::collaborators::CollaboratorKind;

    let directory = std::env::temp_dir().join(format!(
        "workforce-kind-{}",
        bezotcorp_site_common::new_uuid(),
    ));

    let registry = Registry::open(&directory).unwrap();

    let human_id = registry
        .register_kind("human", CollaboratorKind::Human)
        .unwrap();

    let ai_id = registry.register("assistant").unwrap();

    assert_ne!(human_id, ai_id);

    let reopened = Registry::open(&directory).unwrap();

    assert_eq!(
        reopened.show("human").unwrap()["kind"],
        "human",
    );

    assert_eq!(
        reopened.show("assistant").unwrap()["kind"],
        "artificial_intelligence",
    );

    let listing = reopened.list().unwrap();

    assert_eq!(listing["count"], 2);
    assert_eq!(listing["counts_by_kind"]["human"], 1);
    assert_eq!(
        listing["counts_by_kind"]["artificial_intelligence"],
        1,
    );

    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn registration_cannot_change_collaborator_kind() {
    use crate::collaborators::{Registry};
use crate::graphs::nodes::entities::collaborators::CollaboratorKind;

    let directory = std::env::temp_dir().join(format!(
        "workforce-kind-conflict-{}",
        bezotcorp_site_common::new_uuid(),
    ));

    let registry = Registry::open(&directory).unwrap();

    let id = registry
        .register_kind("human", CollaboratorKind::Human)
        .unwrap();

    assert!(registry.register("human").is_err());

    assert_eq!(
        registry
            .register_kind("human", CollaboratorKind::Human)
            .unwrap(),
        id,
    );

    assert_eq!(
        registry.show("human").unwrap()["kind"],
        "human",
    );

    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn registry_persists_graph_collaborator() -> io::Result<()> {
    use crate::graphs::nodes::entities::collaborators::{
        Collaborator, CollaboratorKind,
    };

    let directory = std::env::temp_dir().join(format!(
        "workforce-graph-collaborator-{}",
        new_uuid(),
    ));

    let result = (|| -> io::Result<()> {
        let registry = Registry::open(&directory)?;

        let id = registry.register_kind(
            "human",
            CollaboratorKind::Human,
        )?;

        let content = fs::read(directory.join("registry.json"))?;

        let records: std::collections::BTreeMap<String, Collaborator> =
            serde_json::from_slice(&content)
                .map_err(bezotcorp_site_common::invalid_data)?;

        let collaborator = records.get("human").unwrap();

        assert_eq!(collaborator.id().to_string(), id);
        assert_eq!(collaborator.kind(), CollaboratorKind::Human);

        let reopened = Registry::open(&directory)?;

        assert_eq!(
            reopened.register_kind("human", CollaboratorKind::Human)?,
            id,
        );

        assert_eq!(
            reopened.show("human")?["created_at"],
            serde_json::json!(collaborator.created_at()),
        );

        Ok(())
    })();

    fs::remove_dir_all(&directory)?;

    result
}
