use std::{error::Error, io};

use serde_json::Value;

use crate::operations::{AdministrativeAct, DecisionOperations};
use crate::{GraphDocument, NodeId, Organization, Transaction, TypeqlLiteral};

pub struct OrganizationOperations<'a> {
    transaction: &'a Transaction,
}

impl<'a> OrganizationOperations<'a> {
    pub fn new(transaction: &'a Transaction) -> Self {
        Self { transaction }
    }

    pub async fn create(
        &self,
        name: &str,
    ) -> Result<Value, Box<dyn Error>> {
        let organization = Organization::new(name)?;

        let id = TypeqlLiteral::node(organization.id());

        let name = TypeqlLiteral::string(
            organization.name(),
        )?;

        let created_at = TypeqlLiteral::datetime(organization.created_at());

        let query = format!(
            "insert $organization isa organization, \
             has graph-id {id}, \
             has hierarchy-revision {id}, \
             has display-name {name}, \
             has created-at {created_at};"
        );

        self.transaction.write(&query).await?;

        self.read(organization.id()).await
    }

    pub async fn rename(
        &self,
        act: &AdministrativeAct,
        name: &str,
    ) -> Result<Value, Box<dyn Error>> {
        let id = act.organization();
        let organization = Organization::new(name)?;

        let identifier = TypeqlLiteral::node(id);

        let name = TypeqlLiteral::string(
            organization.name(),
        )?;

        let query = format!(
            "match $organization isa organization, \
             has graph-id {identifier}, \
             has display-name $previous; \
             delete has $previous of $organization; \
             insert $organization has display-name {name};"
        );

        self.transaction
            .write_once(&query, "Unknown organization")
            .await?;

        DecisionOperations::new(self.transaction)
            .record(act, "rename", "organization", &identifier)
            .await?;

        self.read(id).await
    }

    pub async fn read(
        &self,
        id: NodeId,
    ) -> Result<Value, Box<dyn Error>> {
        let identifier = TypeqlLiteral::node(id);

        let query = format!(
            "match $organization isa organization, \
             has graph-id {identifier}; \
             fetch {{ \
                 \"id\": $organization.graph-id, \
                 \"name\": $organization.display-name, \
                 \"created_at\": $organization.created-at \
             }};"
        );

        let mut documents = self.transaction.documents(&query).await?;

        match documents.len() {
            0 => Err(io::Error::new(
                io::ErrorKind::NotFound,
                "Unknown organization",
            ).into()),
            1 => Ok(documents.remove(0).into_value()),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Duplicate organization identifier",
            ).into()),
        }
    }

    pub async fn list(
        &self,
    ) -> Result<Vec<Value>, Box<dyn Error>> {
        let documents = self.transaction.documents(
            "match $organization isa organization; \
             fetch { \
                 \"id\": $organization.graph-id, \
                 \"name\": $organization.display-name, \
                 \"created_at\": $organization.created-at \
             };"
        ).await?;

        Ok(documents
            .into_iter()
            .map(GraphDocument::into_value)
            .collect())
    }
}
