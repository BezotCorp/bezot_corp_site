use std::error::Error;

#[path = "../typedb_connection.rs"]
mod typedb_connection;

use typedb_connection::TypeDbConnection;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let connection = TypeDbConnection::from_environment().await?;
    connection.initialize_schema().await?;
    println!("Workforce graph schema applied");
    Ok(())
}
