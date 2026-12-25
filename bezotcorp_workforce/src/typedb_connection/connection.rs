use std::error::Error;

use typedb_driver::{
    Addresses, Credentials, DriverOptions, DriverTlsConfig, TransactionType, TypeDBDriver,
};

use crate::typedb_connection::Transaction;

pub(crate) struct Connection {
    driver: TypeDBDriver,
}

impl Connection {
    pub(crate) async fn open(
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

    pub(crate) async fn transaction(
        &self,
        database: &str,
        kind: TransactionType,
    ) -> Result<Transaction, Box<dyn Error>> {
        Transaction::open(&self.driver, database, kind).await
    }
}
