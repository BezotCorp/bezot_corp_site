use std::{collections::BTreeSet, io};

use bezotcorp_common_graph::{Contract, ContractOperations, ContractStatus, EdgeId, NodeId};
use bezotcorp_site_common::{CalendarDate, invalid_data};
use serde_json::{Value, json};

use crate::administration::Administration;
use crate::graph::Graph;

/// Contracts between organizations and collaborators, kept in the graph.
/// They are legal relations and grant no technical permission. Only an
/// administrator of the contracting organization records a decision on them.
pub(crate) struct ContractRegistry<'a> {
    graph: &'a Graph,
    collaborator: NodeId,
}

impl<'a> ContractRegistry<'a> {
    pub(crate) fn new(graph: &'a Graph, collaborator: NodeId) -> Self {
        Self {
            graph,
            collaborator,
        }
    }

    pub(crate) fn propose(
        &self,
        administration: &Administration<'_>,
        key: &str,
        starts_at: &str,
        ends_at: Option<&str>,
        terms: &str,
        proposed_at: &str,
    ) -> io::Result<Value> {
        let contract = Contract::propose(
            administration.organization(),
            self.collaborator,
            starts_at,
            ends_at,
            terms,
            proposed_at,
        )?;

        administration.decide(key, "contract", "proposed", async |transaction, act| {
            ContractOperations::new(transaction)
                .propose_no_retroactive_date(act, &contract)
                .await
        })?;

        serde_json::to_value(contract).map_err(invalid_data)
    }

    pub(crate) fn transition(
        &self,
        administration: &Administration<'_>,
        key: &str,
        id: &str,
        status: ContractStatus,
        date: &str,
    ) -> io::Result<Value> {
        let id = EdgeId::parse(id)?;

        let contract = administration.decide(
            key,
            "contract",
            status.as_str(),
            async |transaction, act| {
                ContractOperations::new(transaction)
                    .transition_no_retroactive_date(act, self.collaborator, id, status, date)
                    .await
            },
        )?;

        serde_json::to_value(contract).map_err(invalid_data)
    }

    pub(crate) fn read(&self, id: &str, organization: Option<NodeId>) -> io::Result<Value> {
        let id = EdgeId::parse(id)?;

        let contract = self.graph.read(async |transaction| {
            ContractOperations::new(transaction)
                .read(self.collaborator, id)
                .await
        })?;

        if organization.is_some_and(|organization| contract.organization_id() != organization) {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "Unknown contract in organization",
            ));
        }

        serde_json::to_value(contract).map_err(invalid_data)
    }

    pub(crate) fn effective_contracts(
        &self,
        organization: NodeId,
        date: &str,
    ) -> io::Result<Vec<String>> {
        CalendarDate::parse(date)?;
        let mut identifiers = Vec::new();

        for contract in self.load()? {
            if contract.organization_id() == organization && contract.is_effective_at(date)? {
                identifiers.push(contract.id().to_string());
            }
        }

        Ok(identifiers)
    }

    pub(crate) fn context(&self, date: &str) -> io::Result<Value> {
        Self::summary(&self.load()?, date)
    }

    /// State of the given contracts at a date, whoever they concern.
    pub(crate) fn summary<'b>(
        contracts: impl IntoIterator<Item = &'b Contract>,
        date: &str,
    ) -> io::Result<Value> {
        CalendarDate::parse(date)?;

        let mut effective = 0;
        let mut organizations = BTreeSet::new();
        let mut entries = Vec::new();

        for contract in contracts {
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

    fn load(&self) -> io::Result<Vec<Contract>> {
        self.graph.read(async |transaction| {
            ContractOperations::new(transaction)
                .list(Some(self.collaborator))
                .await
        })
    }
}
