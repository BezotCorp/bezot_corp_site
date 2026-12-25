use std::{error::Error, io};

use serde_json::Value;

use crate::{NodeId, Organization, Transaction, TypeqlLiteral};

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

        let id = TypeqlLiteral::string(
            &organization.id().to_string(),
        )?;

        let name = TypeqlLiteral::string(
            organization.name(),
        )?;

        let created_at = TypeqlLiteral::datetime(
            &organization.created_at().to_string(),
        )?;

        let query = format!(
            "insert $organization isa organization, \
             has graph-id {id}, \
             has display-name {name}, \
             has created-at {created_at};"
        );

        self.transaction.execute(&query).await?;

        self.read(organization.id()).await
    }

    pub async fn rename(
        &self,
        id: NodeId,
        name: &str,
    ) -> Result<Value, Box<dyn Error>> {
        let organization = Organization::new(name)?;

        self.read(id).await?;

        let identifier = TypeqlLiteral::string(
            &id.to_string(),
        )?;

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

        self.transaction.execute(&query).await?;

        self.read(id).await
    }

    pub async fn read(
        &self,
        id: NodeId,
    ) -> Result<Value, Box<dyn Error>> {
        let identifier = TypeqlLiteral::string(
            &id.to_string(),
        )?;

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
            1 => Ok(documents.remove(0)),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Duplicate organization identifier",
            ).into()),
        }
    }

    pub async fn list(
        &self,
    ) -> Result<Vec<Value>, Box<dyn Error>> {
        self.transaction.documents(
            "match $organization isa organization; \
             fetch { \
                 \"id\": $organization.graph-id, \
                 \"name\": $organization.display-name, \
                 \"created_at\": $organization.created-at \
             };"
        ).await
    }
}
