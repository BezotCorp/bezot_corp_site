use std::{env, error::Error};

use typedb_driver::{
    Addresses, Credentials, DriverOptions, DriverTlsConfig, TransactionType, TypeDBDriver,
};

pub(crate) struct TypeDbConnection {
    driver: TypeDBDriver,
    database: String,
}

impl TypeDbConnection {
    pub(crate) async fn from_environment() -> Result<Self, Box<dyn Error>> {
        let address = env::var("WORKFORCE_TYPEDB_ADDRESS")?;
        let database = env::var("WORKFORCE_TYPEDB_DATABASE")?;
        let username = env::var("WORKFORCE_TYPEDB_USERNAME")?;
        let password = env::var("WORKFORCE_TYPEDB_PASSWORD")?;
        let tls = match env::var("WORKFORCE_TYPEDB_TLS")?.as_str() {
            "true" => DriverTlsConfig::enabled_with_native_root_ca(),
            "false" => DriverTlsConfig::disabled(),
            _ => return Err("WORKFORCE_TYPEDB_TLS must be true or false".into()),
        };

        let driver = TypeDBDriver::new(
            Addresses::try_from_address_str(&address)?,
            Credentials::new(&username, &password),
            DriverOptions::new(tls),
        )
        .await?;

        Ok(Self { driver, database })
    }

    pub(crate) async fn initialize_schema(&self) -> Result<(), Box<dyn Error>> {
        let transaction = self
            .driver
            .transaction(&self.database, TransactionType::Schema)
            .await?;

        transaction.query(include_str!("graphs/schema.tql")).await?;
        transaction.commit().await?;
        Ok(())
    }

    pub(crate) async fn execute_write(&self, query: &str) -> Result<(), Box<dyn Error>> {
        let transaction = self
            .driver
            .transaction(&self.database, TransactionType::Write)
            .await?;

        transaction.query(query).await?;
        transaction.commit().await?;
        Ok(())
    }
}
