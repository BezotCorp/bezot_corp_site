use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    io,
};

use bezotcorp_common_graph::{
    AssignmentKind, AuthorizationOperations, HierarchyOperations, Justification, NodeId,
    OrganizationOperations, Transaction,
};
use bezotcorp_site_common::Timestamp;
use serde_json::{Value, json};

use crate::administration::Administration;
use crate::collaborators::ProfessionalContext;
use crate::graph::Graph;

/// What a collaborator may do in one organization at the instant it was
/// read. It is never kept: whoever needs to authorize something reads
/// another one.
pub(crate) struct AccessSnapshot {
    organization_id: NodeId,
    professional: ProfessionalContext,
    justifications: Vec<Justification>,
}

impl AccessSnapshot {
    pub(crate) fn load(
        graph: &Graph,
        organization: NodeId,
        collaborator: NodeId,
    ) -> io::Result<Self> {
        graph.read(async |transaction| {
            let held = Self::load_all(transaction, Some(organization), Some(collaborator))
                .await?
                .remove(&collaborator)
                .and_then(|mut snapshots| snapshots.pop());

            if let Some(access) = held {
                return Ok(access);
            }

            // Holding nothing is a valid situation; an unknown organization
            // is not.
            let description = OrganizationOperations::new(transaction)
                .read(organization)
                .await?;

            Ok(Self {
                organization_id: organization,
                professional: ProfessionalContext::new(
                    description["name"].as_str().unwrap_or_default().to_string(),
                    Vec::new(),
                    Vec::new(),
                ),
                justifications: Vec::new(),
            })
        })
    }

    /// Snapshots by collaborator, one for each organization where they hold
    /// something.
    pub(crate) async fn load_all(
        transaction: &Transaction,
        organization: Option<NodeId>,
        collaborator: Option<NodeId>,
    ) -> Result<BTreeMap<NodeId, Vec<Self>>, Box<dyn Error>> {
        let mut snapshots = BTreeMap::<NodeId, Vec<Self>>::new();

        let date = Administration::today()?;
        let mut reporting = BTreeMap::new();
        for access in AuthorizationOperations::new(transaction)
            .resolve(organization, collaborator, &date, Timestamp::now())
            .await?
        {
            let organization_id = access.organization_id();
            if let std::collections::btree_map::Entry::Vacant(entry) =
                reporting.entry(organization_id)
            {
                let context = HierarchyOperations::new(transaction)
                    .reporting(organization_id, collaborator, &date)
                    .await?;
                entry.insert(context);
            }
            let relationships = reporting
                .get_mut(&organization_id)
                .and_then(|contexts| contexts.remove(&access.collaborator_id()))
                .unwrap_or_default();

            snapshots
                .entry(access.collaborator_id())
                .or_default()
                .push(Self {
                    organization_id: access.organization_id(),
                    professional: ProfessionalContext::from_access(&access)
                        .with_reporting(relationships),
                    justifications: access.justifications().to_vec(),
                });
        }

        Ok(snapshots)
    }

    /// Whether the collaborator holds anything in the organization, even
    /// suspended.
    pub(crate) fn is_member(&self) -> bool {
        !self.justifications.is_empty() || !self.professional.is_empty()
    }

    pub(crate) fn organization_id(&self) -> NodeId {
        self.organization_id
    }

    pub(crate) fn professional(&self) -> &ProfessionalContext {
        &self.professional
    }

    pub(crate) fn justifications(&self) -> &[Justification] {
        &self.justifications
    }

    pub(crate) fn effective(&self) -> Vec<String> {
        self.permissions(|source| !source.is_suspended())
    }

    pub(crate) fn context(&self) -> Value {
        json!({
            "required_by_position":
                self.permissions(|source| source.source() == AssignmentKind::Position),
            "individual_responsibilities":
                self.permissions(|source| source.source() == AssignmentKind::Responsibility),
            "individual_grants":
                self.permissions(|source| source.source() == AssignmentKind::Permission),
            "suspended": self.permissions(Justification::is_suspended),
            "effective": self.effective(),
        })
    }

    fn permissions(&self, selected: impl Fn(&Justification) -> bool) -> Vec<String> {
        self.justifications
            .iter()
            .filter(|source| selected(source))
            .map(|source| source.permission().to_string())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }
}
