use std::io;

use serde_json::json;

use crate::tools::registry::ToolRegistry;

#[test]
fn only_granted_tools_are_exposed() {
    let registry = ToolRegistry::new(
        json!([
            {"type": "read"},
            {"type": "write"},
        ]),
        &["read".to_string()],
    )
    .unwrap();

    assert_eq!(
        registry.descriptions(),
        json!([
            {"type": "read"},
            {"type": "finish_session"},
        ]),
    );
}

#[test]
fn unauthorized_tools_cannot_be_executed() {
    let registry = ToolRegistry::new(
        json!([
            {"type": "read"},
            {"type": "write"},
        ]),
        &["read".to_string()],
    )
    .unwrap();

    let action = json!({"type": "write"});

    let error = registry.authorize(&action).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied,);
}

#[test]
fn unknown_permissions_are_rejected() {
    assert!(ToolRegistry::new(json!([{"type": "read"}]), &["unknown".to_string()],).is_err());
}

#[test]
fn duplicate_permissions_are_rejected() {
    assert!(ToolRegistry::new(
        json!([{"type": "read"}]),
        &["read".to_string(), "read".to_string()],
    )
    .is_err());
}

#[test]
fn collaborator_can_always_finish_session() {
    let registry = ToolRegistry::new(json!([]), &[]).unwrap();

    let action = json!({"type": "finish_session"});

    assert_eq!(registry.authorize(&action).unwrap(), "finish_session",);
}
