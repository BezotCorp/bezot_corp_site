use std::{error::Error, time::Duration};

use typedb_driver::{
    Addresses, Credentials, DriverOptions, DriverTlsConfig, TransactionType, TypeDBDriver,
};

use crate::typedb_connection::Transaction;

const MAXIMUM_ATTEMPTS: u32 = 8;
const RETRY_DELAY: Duration = Duration::from_millis(20);

/// Code of a commit refused because another one happened meanwhile.
const ISOLATION_CONFLICT: &str = "[STC2]";

pub struct Connection {
    driver: TypeDBDriver,
}

impl Connection {
    pub async fn open(
        address: &str,
        username: &str,
        password: &str,
        tls: bool,
    ) -> Result<Self, Box<dyn Error>> {
        let tls = if tls {
            DriverTlsConfig::enabled_with_native_root_ca()
        } else {
            DriverTlsConfig::disabled()
        };

        let driver = TypeDBDriver::new(
            Addresses::try_from_address_str(address)?,
            Credentials::new(username, password),
            DriverOptions::new(tls),
        )
        .await?;

        Ok(Self { driver })
    }

    /// Creates the database if needed and applies a schema to it. Applying
    /// the same schema again changes nothing, and several processes may do it
    /// at the same time.
    pub async fn define(&self, database: &str, schema: &str) -> Result<(), Box<dyn Error>> {
        self.ensure_database(database).await?;

        let mut attempt = 1;

        loop {
            let transaction = self.transaction(database, TransactionType::Schema).await?;

            transaction.define(schema).await?;

            match transaction.commit().await {
                Err(error) if Self::may_retry(error.as_ref(), attempt) => {
                    tokio::time::sleep(RETRY_DELAY * attempt).await;
                    attempt += 1;
                }
                result => return result,
            }
        }
    }

    async fn ensure_database(&self, database: &str) -> Result<(), Box<dyn Error>> {
        let databases = self.driver.databases();

        if databases.contains(database).await? {
            return Ok(());
        }

        let Err(error) = databases.create(database).await else {
            return Ok(());
        };

        // Another process may have created it since the check.
        if databases.contains(database).await? {
            return Ok(());
        }

        Err(error.into())
    }

    fn may_retry(error: &(dyn Error + 'static), attempt: u32) -> bool {
        attempt < MAXIMUM_ATTEMPTS && error.to_string().contains(ISOLATION_CONFLICT)
    }

    async fn transaction(
        &self,
        database: &str,
        kind: TransactionType,
    ) -> Result<Transaction, Box<dyn Error>> {
        Transaction::open(&self.driver, database, kind).await
    }

    /// Runs an operation on a consistent view of the graph.
    pub async fn read<T>(
        &self,
        database: &str,
        operation: impl AsyncFn(&Transaction) -> Result<T, Box<dyn Error>>,
    ) -> Result<T, Box<dyn Error>> {
        let transaction = self.transaction(database, TransactionType::Read).await?;

        operation(&transaction).await
    }

    /// Runs an operation and commits it, entirely or not at all.
    ///
    /// TypeDB refuses a commit when another one touched the same uniqueness
    /// constraints in the meantime. Nothing was written then: the operation
    /// runs again, checks included, on the state left by the other one.
    pub async fn write<T>(
        &self,
        database: &str,
        operation: impl AsyncFn(&Transaction) -> Result<T, Box<dyn Error>>,
    ) -> Result<T, Box<dyn Error>> {
        let mut attempt = 1;

        loop {
            let transaction = self.transaction(database, TransactionType::Write).await?;
            let result = operation(&transaction).await?;

            match transaction.commit().await {
                Ok(()) => return Ok(result),
                Err(error) if Self::may_retry(error.as_ref(), attempt) => {
                    tokio::time::sleep(RETRY_DELAY * attempt).await;
                    attempt += 1;
                }
                Err(error) => return Err(error),
            }
        }
    }
}
