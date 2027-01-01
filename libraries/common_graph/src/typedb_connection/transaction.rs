use std::{error::Error, io};

use futures_util::TryStreamExt;
use typedb_driver::{Transaction as DriverTransaction, TransactionType, TypeDBDriver};

use bezotcorp_site_common::invalid_data;

use crate::typedb_connection::GraphDocument;

pub struct Transaction {
    inner: DriverTransaction,
}

impl Transaction {
    pub(crate) async fn open(
        driver: &TypeDBDriver,
        database: &str,
        kind: TransactionType,
    ) -> Result<Self, Box<dyn Error>> {
        let inner = driver.transaction(database, kind).await?;
        Ok(Self { inner })
    }

    /// Runs a schema definition.
    pub(crate) async fn define(&self, query: &str) -> Result<(), Box<dyn Error>> {
        self.inner.query(query).await?;
        Ok(())
    }

    /// Runs a write query and tells how many matches it was applied to. A
    /// write preceded by a `match` does nothing, silently, when it matches
    /// nothing.
    pub async fn write(&self, query: &str) -> Result<usize, Box<dyn Error>> {
        let rows = self
            .inner
            .query(query)
            .await?
            .into_rows()
            .try_collect::<Vec<_>>()
            .await?;

        Ok(rows.len())
    }

    /// Runs a write query that must apply exactly once.
    pub(crate) async fn write_once(
        &self,
        query: &str,
        missing: &str,
    ) -> Result<(), Box<dyn Error>> {
        match self.write(query).await? {
            1 => Ok(()),
            0 => Err(io::Error::new(io::ErrorKind::NotFound, missing).into()),
            _ => Err(invalid_data("Graph write matched several records").into()),
        }
    }

    pub async fn documents(&self, query: &str) -> Result<Vec<GraphDocument>, Box<dyn Error>> {
        let documents = self
            .inner
            .query(query)
            .await?
            .into_documents()
            .try_collect::<Vec<_>>()
            .await?;

        documents
            .into_iter()
            .map(|document| {
                serde_json::from_str(&document.into_json().to_string())
                    .map(GraphDocument::new)
                    .map_err(Into::into)
            })
            .collect()
    }

    pub(crate) async fn commit(self) -> Result<(), Box<dyn Error>> {
        self.inner.commit().await?;
        Ok(())
    }
}
