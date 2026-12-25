use std::error::Error;

use futures_util::TryStreamExt;
use serde_json::Value;
use typedb_driver::{Transaction as DriverTransaction, TransactionType, TypeDBDriver};

pub(crate) struct Transaction {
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

    pub(crate) async fn execute(&self, query: &str) -> Result<(), Box<dyn Error>> {
        self.inner.query(query).await?;
        Ok(())
    }

    pub(crate) async fn documents(
        &self,
        query: &str,
    ) -> Result<Vec<Value>, Box<dyn Error>> {
        let documents = self.inner
            .query(query)
            .await?
            .into_documents()
            .try_collect::<Vec<_>>()
            .await?;

        documents
            .into_iter()
            .map(|document| {
                serde_json::from_str(&document.into_json().to_string())
                    .map_err(Into::into)
            })
            .collect()
    }

    pub(crate) async fn commit(self) -> Result<(), Box<dyn Error>> {
        self.inner.commit().await?;
        Ok(())
    }
}
