use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    io,
};

use bezotcorp_site_common::{CalendarDate, Timestamp, invalid_data, today_yyyy_mm_dd};
use serde_json::{Value, json};

use crate::operations::{
    AdministrativeAct, AuthorizationOperations, DecisionOperations, OrganizationalOperations,
    ReportingContext, StructuralRevocation, require_no_retroactive_date,
};
use crate::{EdgeId, GraphDocument, NodeId, Transaction, TypeqlLiteral};

/// A reporting graph is scoped to an organization. Edges connect positions,
/// never collaborator kinds or permissions.
pub struct HierarchyOperations<'a> {
    transaction: &'a Transaction,
}

impl<'a> HierarchyOperations<'a> {
    pub fn new(transaction: &'a Transaction) -> Self {
        Self { transaction }
    }

    pub async fn attach(
        &self,
        act: &AdministrativeAct,
        superior: NodeId,
        subordinate: NodeId,
    ) -> Result<EdgeId, Box<dyn Error>> {
        if superior == subordinate {
            return Err(invalid_data("A position cannot report to itself").into());
        }

        let organization = act.organization();
        let today = CalendarDate::parse(&today_yyyy_mm_dd())?;
        let structure = OrganizationalOperations::new(self.transaction);
        structure
            .require_owned(organization, "position", superior)
            .await?;
        structure
            .require_owned(organization, "position", subordinate)
            .await?;
        let positions = self.active_positions(organization, &today).await?;
        if !positions.contains(&superior) || !positions.contains(&subordinate) {
            return Err(invalid_data(
                "Both reporting positions must be attached to the organization",
            )
            .into());
        }

        // All writers replace the same organization-owned revision in their
        // transaction: concurrent edits must not validate against separate
        // snapshots and jointly introduce a cycle.
        self.advance_revision(organization).await?;
        let mut pairs = Self::pairs(&self.active_links(organization, &today).await?)?;
        if !pairs.insert((superior, subordinate)) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Reporting relationship already exists",
            )
            .into());
        }
        Self::require_acyclic(&pairs)?;

        let id = EdgeId::new();
        let identifier = TypeqlLiteral::edge(id);
        let created = TypeqlLiteral::datetime(Timestamp::now());
        let org = TypeqlLiteral::node(organization);
        let manager = TypeqlLiteral::node(superior);
        let report = TypeqlLiteral::node(subordinate);
        let key = TypeqlLiteral::string(&format!(
            "position-reporting/{organization}/{superior}/{subordinate}"
        ))?;

        self.transaction.write_once(&format!(
            "match $org isa organization, has graph-id {org}; \
             $superior isa position, has graph-id {manager}; \
             $subordinate isa position, has graph-id {report}; \
             insert $link isa position-reporting, links (organization: $org, superior: $superior, subordinate: $subordinate), \
             has graph-id {identifier}, has exclusive-key {key}, has created-at {created};"
        ), "Unknown reporting participant").await?;

        DecisionOperations::new(self.transaction)
            .record(act, "attach", "position-reporting", &identifier)
            .await?;
        Ok(id)
    }

    pub async fn detach_no_retroactive_date(
        &self,
        act: &AdministrativeAct,
        id: EdgeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        require_no_retroactive_date(date)?;
        self.detach(act, id, date).await
    }

    /// Allows an effective date before the recording date.
    pub async fn detach_with_retroactive_date(
        &self,
        act: &AdministrativeAct,
        id: EdgeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        self.detach(act, id, date).await
    }

    async fn detach(
        &self,
        act: &AdministrativeAct,
        id: EdgeId,
        date: &CalendarDate,
    ) -> Result<(), Box<dyn Error>> {
        self.advance_revision(act.organization()).await?;

        let org = TypeqlLiteral::node(act.organization());
        let scope = format!(
            "$org isa organization, has graph-id {org}; $record links (organization: $org);"
        );
        StructuralRevocation::apply(
            self.transaction,
            act,
            "position-reporting",
            id,
            &scope,
            date,
        )
        .await
    }

    /// All structural reporting links, including closed ones.
    pub async fn history(&self, organization: NodeId) -> Result<Vec<Value>, Box<dyn Error>> {
        Ok(self
            .links(organization, "")
            .await?
            .into_iter()
            .map(GraphDocument::into_value)
            .collect())
    }

    /// Effective reporting links at a date. A detached position does not
    /// confer reporting authority while outside the active structure.
    pub async fn effective(
        &self,
        organization: NodeId,
        date: &CalendarDate,
    ) -> Result<Vec<Value>, Box<dyn Error>> {
        Ok(self
            .effective_links(organization, date)
            .await?
            .into_iter()
            .map(GraphDocument::into_value)
            .collect())
    }

    /// Direct relationships between the holders of effective positions.
    /// The optional subject bounds the returned pairs to one collaborator.
    /// A collaborator holding several positions is described per position.
    pub async fn reporting(
        &self,
        organization: NodeId,
        subject: Option<NodeId>,
        date: &CalendarDate,
    ) -> Result<BTreeMap<NodeId, ReportingContext>, Box<dyn Error>> {
        let links = self.effective_links(organization, date).await?;
        if links.is_empty() {
            return Ok(BTreeMap::new());
        }

        let mut holders = BTreeMap::<NodeId, BTreeMap<NodeId, GraphDocument>>::new();
        for document in AuthorizationOperations::new(self.transaction)
            .positions(Some(organization), None, date)
            .await?
        {
            holders
                .entry(document.node_id("position_id")?)
                .or_default()
                .entry(document.node_id("collaborator_id")?)
                .or_insert(document);
        }

        let mut contexts = BTreeMap::<NodeId, ReportingContext>::new();
        for link in &links {
            let superior = link.node_id("superior_position_id")?;
            let subordinate = link.node_id("subordinate_position_id")?;
            let (Some(managers), Some(reports)) =
                (holders.get(&superior), holders.get(&subordinate))
            else {
                continue;
            };

            for (manager_id, manager) in managers {
                for (report_id, report) in reports {
                    if manager_id == report_id {
                        continue;
                    }
                    if subject.is_none_or(|id| id == *report_id) {
                        contexts
                            .entry(*report_id)
                            .or_default()
                            .reports_to
                            .push(Self::relationship(link, report, manager)?);
                    }
                    if subject.is_none_or(|id| id == *manager_id) {
                        contexts
                            .entry(*manager_id)
                            .or_default()
                            .direct_reports
                            .push(Self::relationship(link, manager, report)?);
                    }
                }
            }
        }
        Ok(contexts)
    }

    fn relationship(
        link: &GraphDocument,
        own: &GraphDocument,
        other: &GraphDocument,
    ) -> io::Result<Value> {
        Ok(json!({
            "reporting_link_id": link.edge_id("id")?,
            "collaborator_id": other.node_id("collaborator_id")?,
            "collaborator": other.text("collaborator")?,
            "position_id": other.node_id("position_id")?,
            "position": other.text("position")?,
            "own_position_id": own.node_id("position_id")?,
            "own_position": own.text("position")?,
        }))
    }

    async fn advance_revision(&self, organization: NodeId) -> Result<(), Box<dyn Error>> {
        let org = TypeqlLiteral::node(organization);
        let revision = TypeqlLiteral::edge(EdgeId::new());
        self.transaction.write_once(&format!(
            "match $org isa organization, has graph-id {org}, has hierarchy-revision $previous; \
             delete has $previous of $org; insert $org has hierarchy-revision {revision};"
        ), "Missing organization hierarchy revision").await
    }

    async fn active_positions(
        &self,
        organization: NodeId,
        date: &CalendarDate,
    ) -> Result<BTreeSet<NodeId>, Box<dyn Error>> {
        let org = TypeqlLiteral::node(organization);
        let documents = self
            .transaction
            .documents(&format!(
                "match $org isa organization, has graph-id {org}; $position isa position; {} \
             fetch {{ \"id\": $position.graph-id }};",
                AuthorizationOperations::position_membership(date),
            ))
            .await?;
        Ok(documents
            .iter()
            .map(|document| document.node_id("id"))
            .collect::<io::Result<_>>()?)
    }

    async fn active_links(
        &self,
        organization: NodeId,
        date: &CalendarDate,
    ) -> Result<Vec<GraphDocument>, Box<dyn Error>> {
        self.links(
            organization,
            &AuthorizationOperations::structural_link(
                "link",
                &TypeqlLiteral::date(date).to_string(),
            ),
        )
        .await
    }

    async fn effective_links(
        &self,
        organization: NodeId,
        date: &CalendarDate,
    ) -> Result<Vec<GraphDocument>, Box<dyn Error>> {
        let links = self.active_links(organization, date).await?;
        Self::require_acyclic(&Self::pairs(&links)?)?;
        let positions = self.active_positions(organization, date).await?;
        let mut effective = Vec::new();
        for link in links {
            if positions.contains(&link.node_id("superior_position_id")?)
                && positions.contains(&link.node_id("subordinate_position_id")?)
            {
                effective.push(link);
            }
        }
        Ok(effective)
    }

    async fn links(
        &self,
        organization: NodeId,
        condition: &str,
    ) -> Result<Vec<GraphDocument>, Box<dyn Error>> {
        let org = TypeqlLiteral::node(organization);
        self.transaction.documents(&format!(
            "match $org isa organization, has graph-id {org}; \
             $link isa position-reporting, links (organization: $org, superior: $superior, subordinate: $subordinate), \
             has graph-id $id; {condition} sort $id; \
             fetch {{ \"id\": $id, \"superior_position_id\": $superior.graph-id, \"superior_position\": $superior.display-name, \
             \"subordinate_position_id\": $subordinate.graph-id, \"subordinate_position\": $subordinate.display-name, \
             \"created_at\": $link.created-at, \"revoked_at\": $link.revoked-at }};"
        )).await
    }

    fn pairs(links: &[GraphDocument]) -> io::Result<BTreeSet<(NodeId, NodeId)>> {
        let mut pairs = BTreeSet::new();
        for link in links {
            if !pairs.insert((
                link.node_id("superior_position_id")?,
                link.node_id("subordinate_position_id")?,
            )) {
                return Err(invalid_data("Duplicate effective reporting relationship"));
            }
        }
        Ok(pairs)
    }

    /// Kahn's algorithm avoids recursion and rejects all cycles, including
    /// those involving currently detached positions that could be reattached.
    fn require_acyclic(pairs: &BTreeSet<(NodeId, NodeId)>) -> io::Result<()> {
        let mut incoming = BTreeMap::<NodeId, usize>::new();
        let mut outgoing = BTreeMap::<NodeId, Vec<NodeId>>::new();
        for (superior, subordinate) in pairs {
            incoming.entry(*superior).or_default();
            *incoming.entry(*subordinate).or_default() += 1;
            outgoing.entry(*superior).or_default().push(*subordinate);
        }
        let mut ready = incoming
            .iter()
            .filter(|(_, count)| **count == 0)
            .map(|(id, _)| *id)
            .collect::<Vec<_>>();
        let mut visited = 0;
        while let Some(id) = ready.pop() {
            visited += 1;
            for subordinate in outgoing.get(&id).into_iter().flatten() {
                let count = incoming
                    .get_mut(subordinate)
                    .ok_or_else(|| invalid_data("Invalid reporting graph"))?;
                *count -= 1;
                if *count == 0 {
                    ready.push(*subordinate);
                }
            }
        }
        if visited != incoming.len() {
            return Err(invalid_data("Reporting hierarchy contains a cycle"));
        }
        Ok(())
    }
}
