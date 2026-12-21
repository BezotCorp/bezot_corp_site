use std::{fs, path::{Path, PathBuf}};

use crate::collaborators::{
    AssignmentTarget, ContractRegistry, ContractStatus,
    Responsibility, RoleProfile,
};

fn directory() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "workforce-contract-assignment-{}",
        bezotcorp_site_common::new_uuid(),
    ));

    fs::create_dir_all(&path).unwrap();

    path
}

fn accepted_contract(
    directory: &Path,
    organization: &str,
    ends_at: Option<&str>,
) -> String {
    let id = ContractRegistry::propose(
        directory,
        organization,
        "2027-01-01",
        ends_at,
        "Collaboration",
        "2026-12-01",
    ).unwrap();

    ContractRegistry::transition(
        directory,
        &id,
        ContractStatus::Accepted,
        "2026-12-02",
        "Accepted",
    ).unwrap();

    id
}

fn permissions(
    directory: &Path,
    organization: &str,
    date: &str,
) -> Vec<String> {
    ContractRegistry::effective_permissions(
        directory,
        organization,
        date,
    ).unwrap()
}

#[test]
fn contract_without_assignment_grants_no_permissions() {
    let path = directory();

    accepted_contract(&path, "organization", None);

    assert!(
        permissions(&path, "organization", "2027-01-01")
            .is_empty()
    );

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn proposed_contract_cannot_receive_assignments() {
    let path = directory();

    let id = ContractRegistry::propose(
        &path,
        "organization",
        "2027-01-01",
        None,
        "Collaboration",
        "2026-12-01",
    ).unwrap();

    assert!(
        ContractRegistry::assign(
            &path,
            &id,
            AssignmentTarget::Position(RoleProfile::Editorial),
            "2027-01-01",
            None,
            "2026-12-02",
        ).is_err()
    );

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn assignments_respect_contract_boundaries() {
    let path = directory();

    let id = accepted_contract(
        &path,
        "organization",
        Some("2027-01-31"),
    );

    for (start, end) in [
        ("2026-12-31", Some("2027-01-10")),
        ("2027-01-01", Some("2027-02-01")),
    ] {
        assert!(
            ContractRegistry::assign(
                &path,
                &id,
                AssignmentTarget::Position(RoleProfile::Editorial),
                start,
                end,
                "2026-12-02",
            ).is_err()
        );
    }

    ContractRegistry::assign(
        &path,
        &id,
        AssignmentTarget::Position(RoleProfile::Editorial),
        "2027-01-01",
        None,
        "2026-12-02",
    ).unwrap();

    assert!(
        permissions(&path, "organization", "2027-01-31")
            .contains(&"create_draft".to_string())
    );

    assert!(
        permissions(&path, "organization", "2027-02-01")
            .is_empty()
    );

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn responsibility_does_not_require_a_position() {
    let path = directory();

    let id = accepted_contract(&path, "organization", None);

    ContractRegistry::assign(
        &path,
        &id,
        AssignmentTarget::Responsibility(Responsibility::Research),
        "2027-01-01",
        None,
        "2026-12-02",
    ).unwrap();

    let effective = permissions(
        &path, "organization", "2027-01-01",
    );

    assert!(effective.contains(&"search_web".to_string()));
    assert!(!effective.contains(&"create_draft".to_string()));

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn permissions_are_never_combined_across_organizations() {
    let path = directory();

    let first = accepted_contract(&path, "first", None);
    let second = accepted_contract(&path, "second", None);

    ContractRegistry::assign(
        &path,
        &first,
        AssignmentTarget::Position(RoleProfile::Editorial),
        "2027-01-01",
        None,
        "2026-12-02",
    ).unwrap();

    ContractRegistry::assign(
        &path,
        &second,
        AssignmentTarget::Position(RoleProfile::General),
        "2027-01-01",
        None,
        "2026-12-02",
    ).unwrap();

    assert!(
        permissions(&path, "first", "2027-01-01")
            .contains(&"create_draft".to_string())
    );

    assert!(
        !permissions(&path, "second", "2027-01-01")
            .contains(&"create_draft".to_string())
    );

    assert!(
        permissions(&path, "unknown", "2027-01-01")
            .is_empty()
    );

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn revoking_one_assignment_preserves_independent_authority() {
    let path = directory();

    let first = accepted_contract(&path, "organization", None);
    let second = accepted_contract(&path, "organization", None);

    let mut assignments = Vec::new();

    for contract in [&first, &second] {
        assignments.push(
            ContractRegistry::assign(
                &path,
                contract,
                AssignmentTarget::Responsibility(
                    Responsibility::Research,
                ),
                "2027-01-01",
                None,
                "2026-12-02",
            ).unwrap()
        );
    }

    ContractRegistry::revoke_assignment(
        &path,
        &first,
        &assignments[0],
        "2027-01-10",
        "End of attribution",
    ).unwrap();

    assert!(
        permissions(&path, "organization", "2027-01-10")
            .contains(&"search_web".to_string())
    );

    ContractRegistry::revoke_assignment(
        &path,
        &second,
        &assignments[1],
        "2027-01-11",
        "End of attribution",
    ).unwrap();

    assert!(
        permissions(&path, "organization", "2027-01-11")
            .is_empty()
    );

    assert!(
        permissions(&path, "organization", "2027-01-09")
            .contains(&"search_web".to_string())
    );

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn suspension_and_resumption_recalculate_permissions() {
    let path = directory();

    let id = accepted_contract(&path, "organization", None);

    ContractRegistry::assign(
        &path,
        &id,
        AssignmentTarget::Position(RoleProfile::Editorial),
        "2027-01-01",
        Some("2027-02-01"),
        "2026-12-02",
    ).unwrap();

    ContractRegistry::transition(
        &path,
        &id,
        ContractStatus::Suspended,
        "2027-01-10",
        "Suspension",
    ).unwrap();

    assert!(
        permissions(&path, "organization", "2027-01-10")
            .is_empty()
    );

    ContractRegistry::transition(
        &path,
        &id,
        ContractStatus::Accepted,
        "2027-02-02",
        "Resumption",
    ).unwrap();

    assert!(
        permissions(&path, "organization", "2027-02-02")
            .is_empty()
    );

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn termination_on_attribution_date_preserves_valid_history() {
    let path = directory();

    let id = accepted_contract(&path, "organization", None);

    ContractRegistry::assign(
        &path,
        &id,
        AssignmentTarget::Position(RoleProfile::Editorial),
        "2027-01-01",
        None,
        "2027-01-01",
    ).unwrap();

    ContractRegistry::transition(
        &path,
        &id,
        ContractStatus::Terminated,
        "2027-01-01",
        "Termination",
    ).unwrap();

    assert!(
        permissions(&path, "organization", "2027-01-01")
            .is_empty()
    );

    assert!(
        ContractRegistry::read(&path, &id).is_ok()
    );

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn concurrent_administration_cannot_modify_assignments() {
    let path = directory();

    let id = accepted_contract(&path, "organization", None);

    let lock =
        crate::collaborators::DirectoryLock::tool_administration(
            &path,
        ).unwrap();

    assert!(
        ContractRegistry::assign(
            &path,
            &id,
            AssignmentTarget::Position(RoleProfile::Editorial),
            "2027-01-01",
            None,
            "2026-12-02",
        ).is_err()
    );

    drop(lock);

    assert!(
        permissions(&path, "organization", "2027-01-01")
            .is_empty()
    );

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn duplicate_persisted_assignments_are_rejected() {
    let path = directory();

    let id = accepted_contract(&path, "organization", None);

    ContractRegistry::assign(
        &path,
        &id,
        AssignmentTarget::Position(RoleProfile::Editorial),
        "2027-01-01",
        None,
        "2026-12-02",
    ).unwrap();

    let file = path.join("contracts.json");

    let mut data: serde_json::Value =
        serde_json::from_slice(
            &fs::read(&file).unwrap(),
        ).unwrap();

    let assignments = data[0]["assignments"]
        .as_array_mut()
        .unwrap();

    assignments.push(assignments[0].clone());

    let invalid = serde_json::to_vec(&data).unwrap();

    fs::write(&file, &invalid).unwrap();

    assert!(
        ContractRegistry::effective_permissions(
            &path,
            "organization",
            "2027-01-01",
        ).is_err()
    );

    assert_eq!(fs::read(&file).unwrap(), invalid);

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn attribution_cannot_predate_latest_contract_decision() {
    let path = directory();
    let id = accepted_contract(&path, "organization", None);

    ContractRegistry::transition(
        &path, &id, ContractStatus::Suspended,
        "2027-01-10", "Suspension",
    ).unwrap();

    let before = fs::read(path.join("contracts.json")).unwrap();

    assert!(ContractRegistry::assign(
        &path, &id,
        AssignmentTarget::Responsibility(Responsibility::Research),
        "2027-01-01", None, "2027-01-09",
    ).is_err());

    assert_eq!(fs::read(path.join("contracts.json")).unwrap(), before);
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn historical_context_excludes_future_contracts_and_decisions() {
    let path = directory();
    let id = accepted_contract(&path, "organization", None);

    ContractRegistry::transition(
        &path, &id, ContractStatus::Terminated,
        "2027-01-10", "Termination",
    ).unwrap();

    let before = ContractRegistry::context(&path, "2026-11-30").unwrap();
    assert_eq!(before["count"], 0);
    let active = ContractRegistry::context(&path, "2027-01-09").unwrap();
    assert_eq!(active["contracts"][0]["status"], "accepted");
    assert_eq!(active["effective_count"], 1);
    let ended = ContractRegistry::context(&path, "2027-01-10").unwrap();
    assert_eq!(ended["contracts"][0]["status"], "terminated");
    assert_eq!(ended["effective_count"], 0);

    fs::remove_dir_all(path).unwrap();
}
