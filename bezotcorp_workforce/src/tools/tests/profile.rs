use crate::tools::profile::Profile;

#[test]
fn rejects_unknown_profiles() {
    assert!(Profile::parse("unknown").is_err());
}

#[test]
fn editorial_permissions_match_registered_tools() {
    let permissions = Profile::Editorial.permissions().unwrap();

    assert!(permissions.iter().any(|name| name == "create_draft"));

    assert!(permissions.iter().any(|name| name == "submit_draft"));

    assert!(!permissions.iter().any(|name| name == "finish_session"));
}
