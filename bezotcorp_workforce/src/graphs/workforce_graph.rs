use bezotcorp_graph::{GraphConnection, GraphConnectionError};

pub(crate) struct WorkforceGraph {
    connection: GraphConnection,
}

impl WorkforceGraph {
    pub(crate) async fn from_environment() -> Result<Self, GraphConnectionError> {
        Ok(Self {
            connection: GraphConnection::from_environment().await?,
        })
    }

    pub(crate) async fn initialize_schema(&self) -> Result<(), GraphConnectionError> {
        self.connection
            .apply_schema(include_str!("schema.tql"))
            .await
    }

    pub(crate) async fn execute_write(&self, query: &str) -> Result<(), GraphConnectionError> {
        self.connection.execute_write(query).await
    }
}
