use std::io;

use bezotcorp_common_graph::{
    AdministrativeAct, AssignmentKind, AssignmentOperations, NodeId, OrganizationOperations,
    Transaction, ValidityPeriod,
};
use serde_json::{Value, json};

use crate::administration::Administration;
use crate::collaborators::OrganizationCatalog;
use crate::graph::Graph;

pub(crate) struct OrganizationRegistry<'a> {
    graph: &'a Graph,
}

impl<'a> OrganizationRegistry<'a> {
    pub(crate) fn new(graph: &'a Graph) -> Self {
        Self { graph }
    }

    /// Creates an organization and, when given, its first administrator.
    pub(crate) fn create(&self, name: &str, administrator: Option<NodeId>) -> io::Result<Value> {
        self.graph.write(async |transaction| {
            let organization = OrganizationOperations::new(transaction)
                .create(name)
                .await?;

            if let Some(administrator) = administrator {
                let id = NodeId::parse(organization["id"].as_str().unwrap_or_default())?;

                Self::found(transaction, id, administrator).await?;
            }

            Ok(organization)
        })
    }

    /// Gives its first administrator to an organization that never had one.
    /// Afterwards, only its administrators can appoint others.
    pub(crate) fn appoint(&self, id: NodeId, administrator: NodeId) -> io::Result<Value> {
        self.graph.write(async |transaction| {
            let organization = OrganizationOperations::new(transaction).read(id).await?;

            Self::found(transaction, id, administrator).await?;

            Ok(organization)
        })
    }

    pub(crate) fn rename(
        &self,
        administration: &Administration<'_>,
        name: &str,
    ) -> io::Result<Value> {
        administration.execute(async |transaction, act| {
            OrganizationOperations::new(transaction)
                .rename(act, name)
                .await
        })
    }

    pub(crate) fn read(&self, id: NodeId) -> io::Result<Value> {
        self.graph
            .read(async |transaction| OrganizationOperations::new(transaction).read(id).await)
    }

    pub(crate) fn list(&self) -> io::Result<Value> {
        let organizations = self
            .graph
            .read(async |transaction| OrganizationOperations::new(transaction).list().await)?;

        Ok(json!({
            "count": organizations.len(),
            "organizations": organizations,
        }))
    }

    async fn found(
        transaction: &Transaction,
        organization: NodeId,
        administrator: NodeId,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let act = AdministrativeAct::new(organization, None, "First administrator")?;
        let assignments = AssignmentOperations::new(transaction);
        let today = Administration::today()?;
        let permission = OrganizationCatalog::new(transaction, &act)
            .permission(Administration::PERMISSION)
            .await?;

        if assignments
            .was_ever_assigned(organization, AssignmentKind::Permission, permission)
            .await?
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "This organization already had an administrator, who alone can appoint others",
            )
            .into());
        }

        assignments
            .assign_no_retroactive_date(
                &act,
                AssignmentKind::Permission,
                administrator,
                permission,
                &ValidityPeriod::new(today.clone(), None)?,
                &today,
            )
            .await?;

        Ok(())
    }
}
