use std::{fs, path::PathBuf};

use crate::collaborators::contract_registry::ContractRegistry;
use crate::collaborators::contract_status::ContractStatus;

fn directory() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "workforce-contracts-{}",
        bezotcorp_site_common::new_uuid(),
    ));

    fs::create_dir_all(&path).unwrap();

    path
}

#[test]
fn proposed_contract_has_no_effective_authority() {
    let path = directory();

    ContractRegistry::propose(
        &path,
        "bezotcorp",
        "2027-01-01",
        None,
        "Editorial collaboration",
        "2026-12-01",
    ).unwrap();

    assert!(
        ContractRegistry::effective_contracts(
            &path,
            "bezotcorp",
            "2027-02-01",
        ).unwrap().is_empty()
    );

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn accepted_contract_respects_validity_period() {
    let path = directory();

    let id = ContractRegistry::propose(
        &path,
        "bezotcorp",
        "2027-01-01",
        Some("2027-01-31"),
        "Temporary collaboration",
        "2026-12-01",
    ).unwrap();

    ContractRegistry::transition(
        &path,
        &id,
        ContractStatus::Accepted,
        "2026-12-02",
        "Accepted",
    ).unwrap();

    for date in ["2026-12-31", "2027-02-01"] {
        assert!(
            ContractRegistry::effective_contracts(
                &path, "bezotcorp", date,
            ).unwrap().is_empty()
        );
    }

    for date in ["2027-01-01", "2027-01-31"] {
        assert_eq!(
            ContractRegistry::effective_contracts(
                &path, "bezotcorp", date,
            ).unwrap(),
            vec![id.clone()],
        );
    }

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn simultaneous_contracts_are_isolated_by_organization() {
    let path = directory();

    let mut ids = Vec::new();

    for organization in ["bezotcorp", "bezotcorp", "other"] {
        let id = ContractRegistry::propose(
            &path,
            organization,
            "2027-01-01",
            None,
            "Collaboration",
            "2026-12-01",
        ).unwrap();

        ContractRegistry::transition(
            &path,
            &id,
            ContractStatus::Accepted,
            "2026-12-02",
            "Accepted",
        ).unwrap();

        ids.push(id);
    }

    assert_eq!(
        ContractRegistry::effective_contracts(
            &path, "bezotcorp", "2027-01-01",
        ).unwrap(),
        ids[..2],
    );

    assert_eq!(
        ContractRegistry::effective_contracts(
            &path, "other", "2027-01-01",
        ).unwrap(),
        vec![ids[2].clone()],
    );

    ContractRegistry::transition(
        &path,
        &ids[0],
        ContractStatus::Suspended,
        "2027-01-02",
        "Temporary suspension",
    ).unwrap();

    assert_eq!(
        ContractRegistry::effective_contracts(
            &path, "bezotcorp", "2027-01-02",
        ).unwrap(),
        vec![ids[1].clone()],
    );

    let context = ContractRegistry::context(
        &path, "2027-01-02",
    ).unwrap();

    assert_eq!(context["count"], 3);
    assert_eq!(context["effective_count"], 2);
    assert_eq!(context["effective_organization_count"], 2);

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn contract_history_preserves_previous_effective_periods() {
    let path = directory();

    let id = ContractRegistry::propose(
        &path,
        "bezotcorp",
        "2027-01-01",
        None,
        "Collaboration",
        "2026-12-01",
    ).unwrap();

    for (status, date) in [
        (ContractStatus::Accepted, "2026-12-02"),
        (ContractStatus::Suspended, "2027-02-01"),
        (ContractStatus::Accepted, "2027-03-01"),
        (ContractStatus::Terminated, "2027-04-01"),
    ] {
        ContractRegistry::transition(
            &path, &id, status, date, "Decision",
        ).unwrap();
    }

    for (date, expected) in [
        ("2027-01-15", true),
        ("2027-02-15", false),
        ("2027-03-15", true),
        ("2027-04-15", false),
    ] {
        assert_eq!(
            !ContractRegistry::effective_contracts(
                &path, "bezotcorp", date,
            ).unwrap().is_empty(),
            expected,
        );
    }

    assert!(
        ContractRegistry::transition(
            &path,
            &id,
            ContractStatus::Accepted,
            "2027-05-01",
            "Invalid resumption",
        ).is_err()
    );

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn refused_contract_cannot_be_activated() {
    let path = directory();

    let id = ContractRegistry::propose(
        &path,
        "bezotcorp",
        "2027-01-01",
        None,
        "Collaboration",
        "2026-12-01",
    ).unwrap();

    ContractRegistry::transition(
        &path,
        &id,
        ContractStatus::Refused,
        "2026-12-02",
        "Proposal refused",
    ).unwrap();

    assert!(
        ContractRegistry::transition(
            &path,
            &id,
            ContractStatus::Accepted,
            "2026-12-03",
            "Invalid acceptance",
        ).is_err()
    );

    assert!(
        ContractRegistry::effective_contracts(
            &path, "bezotcorp", "2027-01-01",
        ).unwrap().is_empty()
    );

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn malformed_contract_storage_is_not_replaced() {
    let path = directory();
    let storage = path.join("contracts.json");

    fs::write(&storage, b"invalid json").unwrap();

    assert!(
        ContractRegistry::propose(
            &path,
            "bezotcorp",
            "2027-01-01",
            None,
            "Collaboration",
            "2026-12-01",
        ).is_err()
    );

    assert_eq!(
        fs::read(&storage).unwrap(),
        b"invalid json",
    );

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn contract_mutation_respects_administration_lock() {
    let path = directory();

    let lock =
        crate::collaborators::DirectoryLock::tool_administration(
            &path,
        ).unwrap();

    assert!(
        ContractRegistry::propose(
            &path,
            "bezotcorp",
            "2027-01-01",
            None,
            "Collaboration",
            "2026-12-01",
        ).is_err()
    );

    assert!(!path.join("contracts.json").exists());

    drop(lock);

    ContractRegistry::propose(
        &path,
        "bezotcorp",
        "2027-01-01",
        None,
        "Collaboration",
        "2026-12-01",
    ).unwrap();

    fs::remove_dir_all(path).unwrap();
}

#[test]
fn invalid_contract_dates_are_rejected() {
    let path = directory();

    for (start, end) in [
        ("2027-02-30", "2027-03-01"),
        ("2027-03-01", "2027-02-01"),
    ] {
        assert!(
            ContractRegistry::propose(
                &path,
                "bezotcorp",
                start,
                Some(end),
                "Collaboration",
                "2026-12-01",
            ).is_err()
        );
    }

    assert!(!path.join("contracts.json").exists());

    fs::remove_dir_all(path).unwrap();
}


#[test]
fn contract_details_preserve_terms_and_decisions() {
    let path = directory();

    let id = ContractRegistry::propose(
        &path,
        "bezotcorp",
        "2027-01-01",
        None,
        "Editorial collaboration",
        "2026-12-01",
    ).unwrap();

    ContractRegistry::transition(
        &path,
        &id,
        ContractStatus::Accepted,
        "2026-12-02",
        "Agreement accepted",
    ).unwrap();

    let contract =
        ContractRegistry::read(&path, &id).unwrap();

    assert_eq!(contract["id"], id);
    assert_eq!(
        contract["terms"],
        "Editorial collaboration",
    );
    assert_eq!(
        contract["events"][0]["status"],
        "proposed",
    );
    assert_eq!(
        contract["events"][1]["status"],
        "accepted",
    );
    assert_eq!(
        contract["events"][1]["reason"],
        "Agreement accepted",
    );

    assert!(
        ContractRegistry::read(
            &path,
            "unknown-contract",
        ).is_err()
    );

    fs::remove_dir_all(path).unwrap();
}
