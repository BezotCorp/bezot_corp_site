use std::{
    collections::BTreeSet,
    io,
    path::Path,
};

use serde_json::{json, Value};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::{
    AssignmentTarget, CalendarDate, DirectoryLock,
};
use crate::graphs::{Contract, ContractStatus, EdgeId, NodeId};

const MAX_CONTRACTS: usize = 4096;
const MAX_STORAGE_BYTES: usize = 16 * 1024 * 1024;

pub(crate) struct ContractRegistry;

impl ContractRegistry {
    pub(crate) fn propose(
        directory: &Path,
        organization_id: &str,
        collaborator_id: NodeId,
        starts_at: &str,
        ends_at: Option<&str>,
        terms: &str,
        proposed_at: &str,
    ) -> io::Result<String> {
        let _lock = DirectoryLock::tool_administration(directory)?;

        let mut contracts = Self::load(directory)?;

        if contracts.len() >= MAX_CONTRACTS {
            return Err(invalid_data("Contract capacity exceeded"));
        }

        let contract = Contract::propose(
            NodeId::parse(organization_id)?,
            collaborator_id,
            starts_at,
            ends_at,
            terms,
            proposed_at,
        )?;

        let id = contract.id();

        if contracts.iter().any(|entry| entry.id() == id) {
            return Err(invalid_data("Contract identifier collision"));
        }

        contracts.push(contract);

        Self::save(directory, &contracts)?;

        Ok(id.to_string())
    }

    pub(crate) fn transition(
        directory: &Path,
        id: &str,
        status: ContractStatus,
        date: &str,
        reason: &str,
    ) -> io::Result<()> {
        let identifier = EdgeId::parse(id)?;

        let _lock = DirectoryLock::tool_administration(directory)?;

        let mut contracts = Self::load(directory)?;

        let contract = contracts.iter_mut()
            .find(|contract| contract.id() == identifier)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "Unknown contract",
                )
            })?;

        contract.transition(status, date, reason)?;

        Self::save(directory, &contracts)
    }

    pub(crate) fn assign(
        directory: &Path,
        contract_id: &str,
        target: AssignmentTarget,
        starts_at: &str,
        ends_at: Option<&str>,
        date: &str,
    ) -> io::Result<String> {
        let identifier = EdgeId::parse(contract_id)?;

        let _lock = DirectoryLock::tool_administration(directory)?;

        let mut contracts = Self::load(directory)?;

        let contract = contracts.iter_mut()
            .find(|contract| contract.id() == identifier)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "Unknown contract",
                )
            })?;

        let id = contract.assign(
            target,
            starts_at,
            ends_at,
            date,
        )?;

        Self::save(directory, &contracts)?;

        Ok(id.to_string())
    }

    pub(crate) fn revoke_assignment(
        directory: &Path,
        contract_id: &str,
        assignment_id: &str,
        date: &str,
        reason: &str,
    ) -> io::Result<()> {
        let identifier = EdgeId::parse(contract_id)?;

        let _lock = DirectoryLock::tool_administration(directory)?;

        let mut contracts = Self::load(directory)?;

        let contract = contracts.iter_mut()
            .find(|contract| contract.id() == identifier)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "Unknown contract",
                )
            })?;

        contract.revoke_assignment(
            EdgeId::parse(assignment_id)?,
            date,
            reason,
        )?;

        Self::save(directory, &contracts)
    }

    pub(crate) fn effective_permissions(
        directory: &Path,
        organization_id: &str,
        date: &str,
    ) -> io::Result<Vec<String>> {
        let organization_id = NodeId::parse(organization_id)?;
        CalendarDate::parse(date)?;

        let mut permissions = BTreeSet::new();

        for contract in Self::load(directory)? {
            if contract.organization_id() == organization_id {
                permissions.extend(
                    contract.effective_permissions(date)?,
                );
            }
        }

        Ok(permissions.into_iter().collect())
    }

    pub(crate) fn effective_contracts(
        directory: &Path,
        organization_id: &str,
        date: &str,
    ) -> io::Result<Vec<String>> {
        let organization_id = NodeId::parse(organization_id)?;
        CalendarDate::parse(date)?;

        let mut identifiers = Vec::new();

        for contract in Self::load(directory)? {
            if contract.organization_id() == organization_id
                && contract.is_effective_at(date)?
            {
                identifiers.push(contract.id().to_string());
            }
        }

        Ok(identifiers)
    }

    pub(crate) fn all(
        directory: &Path,
    ) -> io::Result<Value> {
        serde_json::to_value(Self::load(directory)?)
            .map_err(invalid_data)
    }

    pub(crate) fn context(
        directory: &Path,
        date: &str,
    ) -> io::Result<Value> {
        CalendarDate::parse(date)?;

        let contracts = Self::load(directory)?;

        let mut effective = 0;
        let mut organizations = BTreeSet::new();
        let mut entries = Vec::new();

        for contract in &contracts {
            let Some(status) = contract.status_at(date)? else {
                continue;
            };
            let active = contract.is_effective_at(date)?;

            if active {
                effective += 1;
                organizations.insert(contract.organization_id());
            }

            entries.push(json!({
                "id": contract.id(),
                "organization_id": contract.organization_id(),
                "status": status,
                "effective": active,
            }));
        }

        Ok(json!({
            "count": entries.len(),
            "effective_count": effective,
            "effective_organization_count": organizations.len(),
            "contracts": entries,
        }))
    }

    pub(crate) fn read(
        directory: &Path,
        id: &str,
    ) -> io::Result<Value> {
        let identifier = EdgeId::parse(id)?;

        let contracts = Self::load(directory)?;

        let contract = contracts.iter()
            .find(|contract| contract.id() == identifier)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "Unknown contract",
                )
            })?;

        serde_json::to_value(contract).map_err(invalid_data)
    }

    fn load(directory: &Path) -> io::Result<Vec<Contract>> {
        let storage = Directory::open(directory)?;
        let path = RelativePath::new("contracts.json")?;

        if storage.entry_kind(&path)?.is_none() {
            return Ok(Vec::new());
        }

        let content = File::read(&storage, &path)?;

        if content.len() > MAX_STORAGE_BYTES {
            return Err(invalid_data("Contract storage limit exceeded"));
        }

        let contracts: Vec<Contract> =
            serde_json::from_slice(&content).map_err(invalid_data)?;

        Self::validate(&contracts)?;

        Ok(contracts)
    }

    fn validate(contracts: &[Contract]) -> io::Result<()> {
        if contracts.len() > MAX_CONTRACTS {
            return Err(invalid_data("Contract capacity exceeded"));
        }

        let mut identifiers = BTreeSet::new();

        for contract in contracts {
            contract.validate()?;

            if !identifiers.insert(contract.id()) {
                return Err(invalid_data("Duplicate contract identifier"));
            }
        }

        Ok(())
    }

    fn save(
        directory: &Path,
        contracts: &[Contract],
    ) -> io::Result<()> {
        Self::validate(contracts)?;

        let content =
            serde_json::to_vec_pretty(contracts).map_err(invalid_data)?;

        if content.len() > MAX_STORAGE_BYTES {
            return Err(invalid_data("Contract storage limit exceeded"));
        }

        let storage = Directory::open(directory)?;
        let path = RelativePath::new("contracts.json")?;

        File::replace(&storage, &path, &content)
            .map_err(io::Error::from)
    }
}
