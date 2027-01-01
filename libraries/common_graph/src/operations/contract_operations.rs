use std::{collections::BTreeMap, error::Error, io};

use bezotcorp_site_common::CalendarDate;

use crate::operations::{AdministrativeAct, DecisionOperations, require_no_retroactive_date};
use crate::{
    Contract, ContractEvent, ContractStatus, EdgeId, GraphDocument, NodeId, Transaction,
    TypeqlLiteral,
};

/// Legal relations between organizations and collaborators, with their whole
/// history. They grant no technical permission.
///
/// Every change is an administrative act of the contracting organization.
pub struct ContractOperations<'a> {
    transaction: &'a Transaction,
}

impl<'a> ContractOperations<'a> {
    pub fn new(transaction: &'a Transaction) -> Self {
        Self { transaction }
    }

    pub async fn propose_no_retroactive_date(
        &self,
        act: &AdministrativeAct,
        contract: &Contract,
    ) -> Result<(), Box<dyn Error>> {
        contract.validate()?;
        require_no_retroactive_date(contract.starts_at())?;
        require_no_retroactive_date(&CalendarDate::parse(contract.events()[0].date())?)?;
        self.propose(act, contract).await
    }

    /// Allows an effective date before the recording date.
    pub async fn propose_with_retroactive_date(
        &self,
        act: &AdministrativeAct,
        contract: &Contract,
    ) -> Result<(), Box<dyn Error>> {
        self.propose(act, contract).await
    }

    async fn propose(
        &self,
        act: &AdministrativeAct,
        contract: &Contract,
    ) -> Result<(), Box<dyn Error>> {
        contract.validate()?;
        Self::require_party(act, contract)?;
        if contract.events().len() != 1 || contract.status()? != ContractStatus::Proposed {
            return Err(bezotcorp_site_common::invalid_input(
                "A new contract must contain only its proposal",
            )
            .into());
        }

        let id = TypeqlLiteral::edge(contract.id());
        let organization = TypeqlLiteral::node(contract.organization_id());
        let collaborator = TypeqlLiteral::node(contract.collaborator_id());
        let created = TypeqlLiteral::datetime(contract.created_at());
        let starts = TypeqlLiteral::date(contract.starts_at());
        let terms = TypeqlLiteral::string(contract.terms())?;
        let ends = match contract.ends_at() {
            Some(end) => format!(", has ends-at {}", TypeqlLiteral::date(end)),
            None => String::new(),
        };

        self.transaction
            .write_once(
                &format!(
                    "match $organization isa organization, has graph-id {organization}; \
                     $collaborator isa collaborator, has graph-id {collaborator}; \
                     insert $contract isa contract, \
                     links (organization: $organization, collaborator: $collaborator), \
                     has graph-id {id}, has created-at {created}, \
                     has starts-at {starts}{ends}, has contract-terms {terms};"
                ),
                "Unknown contracting party",
            )
            .await?;

        for event in contract.events() {
            self.insert_event(event).await?;
        }

        DecisionOperations::new(self.transaction)
            .record_dated(
                act,
                "contract-proposed",
                "contract",
                &id,
                &CalendarDate::parse(contract.events()[0].date())?,
                None,
            )
            .await
    }

    /// Records a decision on a contract, for the reason given by the act.
    pub async fn transition_no_retroactive_date(
        &self,
        act: &AdministrativeAct,
        collaborator: NodeId,
        id: EdgeId,
        status: ContractStatus,
        date: &str,
    ) -> Result<Contract, Box<dyn Error>> {
        require_no_retroactive_date(&CalendarDate::parse(date)?)?;
        self.transition(act, collaborator, id, status, date).await
    }

    /// Allows an effective date before the recording date.
    pub async fn transition_with_retroactive_date(
        &self,
        act: &AdministrativeAct,
        collaborator: NodeId,
        id: EdgeId,
        status: ContractStatus,
        date: &str,
    ) -> Result<Contract, Box<dyn Error>> {
        self.transition(act, collaborator, id, status, date).await
    }

    async fn transition(
        &self,
        act: &AdministrativeAct,
        collaborator: NodeId,
        id: EdgeId,
        status: ContractStatus,
        date: &str,
    ) -> Result<Contract, Box<dyn Error>> {
        let mut contract = self.read(collaborator, id).await?;

        Self::require_party(act, &contract)?;
        contract.transition(status, date, act.reason())?;

        if let Some(event) = contract.events().last() {
            self.insert_event(event).await?;
        }

        DecisionOperations::new(self.transaction)
            .record_dated(
                act,
                &format!("contract-{}", status.as_str()),
                "contract",
                &TypeqlLiteral::edge(id),
                &CalendarDate::parse(date)?,
                None,
            )
            .await?;

        Ok(contract)
    }

    pub async fn read(&self, collaborator: NodeId, id: EdgeId) -> Result<Contract, Box<dyn Error>> {
        self.load(Some(collaborator), Some(id))
            .await?
            .pop()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Unknown contract").into())
    }

    /// Contracts of a collaborator, or all of them, oldest first.
    pub async fn list(
        &self,
        collaborator: Option<NodeId>,
    ) -> Result<Vec<Contract>, Box<dyn Error>> {
        self.load(collaborator, None).await
    }

    async fn load(
        &self,
        collaborator: Option<NodeId>,
        id: Option<EdgeId>,
    ) -> Result<Vec<Contract>, Box<dyn Error>> {
        let party = match collaborator {
            Some(id) => format!(", has graph-id {}", TypeqlLiteral::node(id)),
            None => String::new(),
        };
        let identified = match id {
            Some(id) => format!(", has graph-id {}", TypeqlLiteral::edge(id)),
            None => String::new(),
        };
        let matching = format!(
            "$collaborator isa collaborator{party}; \
             $contract isa contract, links (collaborator: $collaborator){identified};"
        );

        let mut events = BTreeMap::<String, Vec<ContractEvent>>::new();

        for document in self
            .transaction
            .documents(&format!(
                "match {matching} \
                 $decision isa contract-decision, links (contract: $contract), \
                 has decision-sequence $sequence; \
                 sort $sequence; \
                 fetch {{ \"id\": $decision.graph-id, \
                 \"created_at\": $decision.created-at, \
                 \"contract_id\": $contract.graph-id, \"sequence\": $sequence, \
                 \"status\": $decision.contract-status, \
                 \"date\": $decision.decision-date, \
                 \"reason\": $decision.decision-reason }};"
            ))
            .await?
        {
            let event = Self::event(&document)?;
            events
                .entry(event.contract_id().to_string())
                .or_default()
                .push(event);
        }

        let documents = self
            .transaction
            .documents(&format!(
                "match {matching} $contract links (organization: $organization), \
                 has created-at $created; \
                 sort $created; \
                 fetch {{ \"id\": $contract.graph-id, \"created_at\": $created, \
                 \"organization_id\": $organization.graph-id, \
                 \"collaborator_id\": $collaborator.graph-id, \
                 \"starts_at\": $contract.starts-at, \"ends_at\": $contract.ends-at, \
                 \"terms\": $contract.contract-terms }};"
            ))
            .await?;

        let contracts = documents
            .iter()
            .map(|document| {
                let id = document.edge_id("id")?;

                let own = events.remove(&id.to_string()).unwrap_or_default();

                Contract::restore(
                    id,
                    document.timestamp("created_at")?,
                    document.node_id("organization_id")?,
                    document.node_id("collaborator_id")?,
                    document.date("starts_at")?,
                    document.optional_date("ends_at")?,
                    document.text("terms")?,
                    own,
                )
                .map_err(Into::into)
            })
            .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
        if !events.is_empty() {
            return Err(bezotcorp_site_common::invalid_data("Unmatched contract decisions").into());
        }
        Ok(contracts)
    }

    fn require_party(act: &AdministrativeAct, contract: &Contract) -> io::Result<()> {
        if contract.organization_id() == act.organization() {
            return Ok(());
        }

        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "This contract belongs to another organization",
        ))
    }

    fn event(document: &GraphDocument) -> Result<ContractEvent, Box<dyn Error>> {
        let date: CalendarDate = document.date("date")?;

        Ok(ContractEvent::restore(
            document.edge_id("id")?,
            document.timestamp("created_at")?,
            document.edge_id("contract_id")?,
            document.sequence("sequence")?,
            serde_json::from_value(document.text("status")?.into())?,
            date,
            document.text("reason")?,
        )?)
    }

    /// The exclusive key holds the rank of the decision: two concurrent
    /// decisions on the same contract cannot both be committed.
    async fn insert_event(&self, event: &ContractEvent) -> Result<(), Box<dyn Error>> {
        let contract = TypeqlLiteral::edge(event.contract_id());
        let id = TypeqlLiteral::edge(event.id());
        let created = TypeqlLiteral::datetime(event.created_at());
        let status = TypeqlLiteral::string(event.status().as_str())?;
        let reason = TypeqlLiteral::string(event.reason())?;
        let sequence = event.sequence();
        let date = event.date();
        let key = TypeqlLiteral::string(&format!(
            "contract-decision/{}/{sequence}",
            event.contract_id(),
        ))?;

        self.transaction
            .write_once(
                &format!(
                    "match $contract isa contract, has graph-id {contract}; \
                     insert $decision isa contract-decision, links (contract: $contract), \
                     has graph-id {id}, has exclusive-key {key}, has created-at {created}, \
                     has decision-date {date}, has decision-sequence {sequence}, \
                     has contract-status {status}, has decision-reason {reason};"
                ),
                "Unknown contract",
            )
            .await
    }
}
