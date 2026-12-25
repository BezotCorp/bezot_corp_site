use std::io;

use serde_json::{Value, json};

use bezotcorp_common_graph::{
    NodeId, OrganizationOperations, TransactionType,
};

use crate::graph_configuration::GraphConfiguration;

pub(crate) struct OrganizationRegistry;

impl OrganizationRegistry {
    pub(crate) async fn create(
        configuration: &GraphConfiguration,
        name: &str,
    ) -> io::Result<Value> {
        let connection = configuration.connect().await?;

        let transaction = connection.transaction(
            configuration.database(),
            TransactionType::Write,
        )
        .await
        .map_err(|error| io::Error::other(error.to_string()))?;

        let result = OrganizationOperations::new(&transaction)
            .create(name)
            .await
            .map_err(|error| io::Error::other(error.to_string()))?;

        transaction.commit().await
            .map_err(|error| io::Error::other(error.to_string()))?;

        Ok(result)
    }

    pub(crate) async fn rename(
        configuration: &GraphConfiguration,
        id: &str,
        name: &str,
    ) -> io::Result<Value> {
        let id = NodeId::parse(id)?;
        let connection = configuration.connect().await?;

        let transaction = connection.transaction(
            configuration.database(),
            TransactionType::Write,
        )
        .await
        .map_err(|error| io::Error::other(error.to_string()))?;

        let result = OrganizationOperations::new(&transaction)
            .rename(id, name)
            .await
            .map_err(|error| io::Error::other(error.to_string()))?;

        transaction.commit().await
            .map_err(|error| io::Error::other(error.to_string()))?;

        Ok(result)
    }

    pub(crate) async fn read(
        configuration: &GraphConfiguration,
        id: &str,
    ) -> io::Result<Value> {
        let id = NodeId::parse(id)?;
        let connection = configuration.connect().await?;

        let transaction = connection.transaction(
            configuration.database(),
            TransactionType::Read,
        )
        .await
        .map_err(|error| io::Error::other(error.to_string()))?;

        OrganizationOperations::new(&transaction)
            .read(id)
            .await
            .map_err(|error| io::Error::other(error.to_string()))
    }

    pub(crate) async fn list(
        configuration: &GraphConfiguration,
    ) -> io::Result<Value> {
        let connection = configuration.connect().await?;

        let transaction = connection.transaction(
            configuration.database(),
            TransactionType::Read,
        )
        .await
        .map_err(|error| io::Error::other(error.to_string()))?;

        let organizations = OrganizationOperations::new(&transaction)
            .list()
            .await
            .map_err(|error| io::Error::other(error.to_string()))?;

        Ok(json!({
            "count": organizations.len(),
            "organizations": organizations,
        }))
    }
}
