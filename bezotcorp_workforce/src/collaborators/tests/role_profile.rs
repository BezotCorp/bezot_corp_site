use crate::collaborators::RoleProfile;

#[test]
fn rejects_unknown_role_profiles() {
    assert!(RoleProfile::parse("unknown").is_err());
}

#[test]
fn editorial_role_requires_editorial_tools() {
    let permissions =
        RoleProfile::Editorial.permissions().unwrap();

    assert!(
        permissions
            .iter()
            .any(|name| name == "create_draft")
    );

    assert!(
        permissions
            .iter()
            .any(|name| name == "submit_draft")
    );

    assert!(
        permissions
            .iter()
            .any(|name| name == "request_hr_interview")
    );

    assert!(
        !permissions
            .iter()
            .any(|name| name == "finish_session")
    );
}

#[test]
fn general_role_does_not_require_editorial_tools() {
    let permissions =
        RoleProfile::General.permissions().unwrap();

    assert!(
        permissions
            .iter()
            .any(|name| name == "request_hr_interview")
    );

    assert!(
        !permissions
            .iter()
            .any(|name| name == "create_draft")
    );
}
