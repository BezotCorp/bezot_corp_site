use std::error::Error;

use typedb_driver::TransactionType;

use super::Connection;

impl Connection {
    pub(crate) async fn initialize_schema(&self) -> Result<(), Box<dyn Error>> {
        let transaction = self
            .driver
            .transaction(&self.database, TransactionType::Schema)
            .await?;

        transaction.query(include_str!("../graphs/schema.tql")).await?;
        transaction.commit().await?;
        Ok(())
    }
}
