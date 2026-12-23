use std::{env, error::Error};

use typedb_driver::{
    Addresses, Credentials, DriverOptions, DriverTlsConfig, TransactionType, TypeDBDriver,
};

const SCHEMA: &str = include_str!("../graphs/schema.tql");

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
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
        Credentials::new(username, password),
        DriverOptions::new(tls)?,
    )
    .await?;

    let transaction = driver.transaction(&database, TransactionType::Schema).await?;
    transaction.query(SCHEMA).await?;
    transaction.commit().await?;

    println!("Workforce graph schema applied");
    Ok(())
}
