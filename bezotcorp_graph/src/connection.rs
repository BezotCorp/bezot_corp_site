use std::{env, error::Error, fmt};

use typedb_driver::{
    Addresses, Credentials, DriverOptions, DriverTlsConfig, TransactionType, TypeDBDriver,
};

pub struct GraphConnection {
    driver: TypeDBDriver,
    database: String,
}

#[derive(Debug)]
pub struct GraphConnectionError(Box<dyn Error + Send + Sync>);

impl fmt::Display for GraphConnectionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl Error for GraphConnectionError {}

impl GraphConnection {
    pub async fn from_environment() -> Result<Self, GraphConnectionError> {
        let address = env::var("BEZOTCORP_GRAPH_ADDRESS")
            .map_err(|error| Self::environment_error(error))?;
        let database = env::var("BEZOTCORP_GRAPH_DATABASE")
            .map_err(|error| Self::environment_error(error))?;
        let username = env::var("BEZOTCORP_GRAPH_USERNAME")
            .map_err(|error| Self::environment_error(error))?;
        let password = env::var("BEZOTCORP_GRAPH_PASSWORD")
            .map_err(|error| Self::environment_error(error))?;
        let tls = match env::var("BEZOTCORP_GRAPH_TLS")
            .map_err(|error| Self::environment_error(error))?
            .as_str()
        {
            "true" => DriverTlsConfig::enabled_with_native_root_ca(),
            "false" => DriverTlsConfig::disabled(),
            _ => return Err(Self::message("BEZOTCORP_GRAPH_TLS must be true or false")),
        };

        let driver = TypeDBDriver::new(
            Addresses::try_from_address_str(&address)
                .map_err(Self::driver_error)?,
            Credentials::new(&username, &password),
            DriverOptions::new(tls),
        )
        .await
        .map_err(Self::driver_error)?;

        Ok(Self { driver, database })
    }

    pub async fn apply_schema(&self, schema: &str) -> Result<(), GraphConnectionError> {
        let transaction = self
            .driver
            .transaction(&self.database, TransactionType::Schema)
            .await
            .map_err(Self::driver_error)?;

        transaction
            .query(schema)
            .await
            .map_err(Self::driver_error)?;

        transaction.commit().await.map_err(Self::driver_error)?;
        Ok(())
    }

    pub async fn execute_write(&self, query: &str) -> Result<(), GraphConnectionError> {
        let transaction = self
            .driver
            .transaction(&self.database, TransactionType::Write)
            .await
            .map_err(Self::driver_error)?;

        transaction
            .query(query)
            .await
            .map_err(Self::driver_error)?;

        transaction.commit().await.map_err(Self::driver_error)?;
        Ok(())
    }

    fn environment_error(error: impl Error + Send + Sync + 'static) -> Self {
        Self(Box::new(error))
    }

    fn driver_error(error: impl Error + Send + Sync + 'static) -> Self {
        Self(Box::new(error))
    }

    fn message(message: &'static str) -> Self {
        Self(message.into())
    }
}
