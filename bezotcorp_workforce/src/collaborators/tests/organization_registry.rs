use std::{fs, path::PathBuf};

use crate::collaborators::{
    DirectoryLock, OrganizationRegistry,
};

fn directory() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "workforce-organizations-{}",
        bezotcorp_site_common::new_uuid(),
    ));

    fs::create_dir_all(&path).unwrap();

    path
}

#[test]
fn empty_registry_contains_no_organizations() {
    let path = directory();

    let result = OrganizationRegistry::list(&path).unwrap();

    assert_eq!(result["count"], 0);
    assert_eq!(
        result["organizations"],
        serde_json::json!([]),
    );

    assert!(!path.join("organizations.json").exists());

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn organizations_have_distinct_uuidv7_identifiers() {
    let path = directory();

    let first =
        OrganizationRegistry::create(&path, "BezotCorp")
            .unwrap();

    let second =
        OrganizationRegistry::create(&path, "BezotCorp")
            .unwrap();

    let first_id = first["id"].as_str().unwrap();
    let second_id = second["id"].as_str().unwrap();

    assert_ne!(first_id, second_id);

    for id in [first_id, second_id] {
        assert_eq!(id.len(), 36);
        assert_eq!(id.as_bytes()[14], b'7');

        assert!(matches!(
            id.as_bytes()[19],
            b'8' | b'9' | b'a' | b'b',
        ));
    }

    assert_eq!(
        OrganizationRegistry::read(&path, first_id).unwrap(),
        first,
    );

    assert_eq!(
        OrganizationRegistry::read(&path, second_id).unwrap(),
        second,
    );

    assert_eq!(
        OrganizationRegistry::list(&path).unwrap()["count"],
        2,
    );

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn renaming_preserves_identity_and_creation_date() {
    let path = directory();

    let original =
        OrganizationRegistry::create(&path, "Original")
            .unwrap();

    let id = original["id"].as_str().unwrap();

    let renamed = OrganizationRegistry::rename(
        &path,
        id,
        "New name",
    ).unwrap();

    assert_eq!(renamed["id"], original["id"]);
    assert_eq!(renamed["created_at"], original["created_at"]);
    assert_eq!(renamed["name"], "New name");

    assert_eq!(
        OrganizationRegistry::read(&path, id).unwrap(),
        renamed,
    );

    assert_eq!(
        OrganizationRegistry::list(&path).unwrap()["count"],
        1,
    );

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn invalid_names_do_not_modify_persistent_state() {
    let path = directory();

    let original =
        OrganizationRegistry::create(&path, "Original")
            .unwrap();

    let id = original["id"].as_str().unwrap();
    let file = path.join("organizations.json");
    let before = fs::read(&file).unwrap();

    for name in [
        "",
        "   ",
        "Invalid\nname",
        "Invalid\0name",
        &"x".repeat(257),
    ] {
        assert!(
            OrganizationRegistry::create(&path, name)
                .is_err()
        );

        assert!(
            OrganizationRegistry::rename(&path, id, name)
                .is_err()
        );

        assert_eq!(fs::read(&file).unwrap(), before);
    }

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn unknown_organization_cannot_be_renamed() {
    let path = directory();

    OrganizationRegistry::create(&path, "Original")
        .unwrap();

    let file = path.join("organizations.json");
    let before = fs::read(&file).unwrap();

    let unknown = bezotcorp_site_common::new_uuid();

    assert_eq!(
        OrganizationRegistry::read(&path, &unknown)
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::NotFound,
    );

    assert_eq!(
        OrganizationRegistry::rename(
            &path,
            &unknown,
            "Unknown",
        ).unwrap_err().kind(),
        std::io::ErrorKind::NotFound,
    );

    assert_eq!(fs::read(&file).unwrap(), before);

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn concurrent_administration_cannot_overwrite_registry() {
    let path = directory();

    let original =
        OrganizationRegistry::create(&path, "Original")
            .unwrap();

    let id = original["id"].as_str().unwrap();
    let file = path.join("organizations.json");
    let before = fs::read(&file).unwrap();

    let lock = DirectoryLock::session(&path).unwrap();

    assert!(
        OrganizationRegistry::create(&path, "Another")
            .is_err()
    );

    assert!(
        OrganizationRegistry::rename(&path, id, "Changed")
            .is_err()
    );

    assert_eq!(fs::read(&file).unwrap(), before);

    drop(lock);

    OrganizationRegistry::rename(&path, id, "Changed")
        .unwrap();

    assert_eq!(
        OrganizationRegistry::read(&path, id).unwrap()["name"],
        "Changed",
    );

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn corrupted_registry_is_never_silently_replaced() {
    let path = directory();

    let original =
        OrganizationRegistry::create(&path, "Original")
            .unwrap();

    let id = original["id"].as_str().unwrap();
    let file = path.join("organizations.json");

    let duplicate = serde_json::json!([
        original.clone(),
        original.clone(),
    ]);

    let mut invalid_id = original.clone();
    invalid_id["id"] =
        serde_json::json!("00000000-0000-4000-8000-000000000000");

    let mut invalid_date = original.clone();
    invalid_date["created_at"] =
        serde_json::json!("2026-02-30");

    let mut invalid_name = original.clone();
    invalid_name["name"] = serde_json::json!("");

    let mut unknown_field = original.clone();
    unknown_field["unexpected"] = serde_json::json!(true);

    let invalid_contents = [
        b"{broken json".to_vec(),
        serde_json::to_vec(&duplicate).unwrap(),
        serde_json::to_vec(&vec![invalid_id]).unwrap(),
        serde_json::to_vec(&vec![invalid_date]).unwrap(),
        serde_json::to_vec(&vec![invalid_name]).unwrap(),
        serde_json::to_vec(&vec![unknown_field]).unwrap(),
    ];

    for invalid in invalid_contents {
        fs::write(&file, &invalid).unwrap();

        assert!(OrganizationRegistry::list(&path).is_err());

        assert!(
            OrganizationRegistry::read(&path, id).is_err()
        );

        assert!(
            OrganizationRegistry::create(&path, "Another")
                .is_err()
        );

        assert!(
            OrganizationRegistry::rename(&path, id, "Changed")
                .is_err()
        );

        assert_eq!(fs::read(&file).unwrap(), invalid);
    }

    fs::remove_dir_all(path).unwrap();
}
