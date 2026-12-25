use std::{cell::RefCell, error::Error, io, rc::Rc};

use bezotcorp_common_graph::{Connection, SCHEMA, Transaction};
use tokio::runtime::Runtime;

use crate::graph_configuration::GraphConfiguration;

/// Synchronous access to the organizational graph.
///
/// One connection is opened at the first use and shared. It holds no
/// authorization: every call reads the current state of the graph.
pub(crate) struct Graph {
    configuration: GraphConfiguration,
    runtime: Runtime,
    connection: RefCell<Option<Rc<Connection>>>,
}

impl Graph {
    pub(crate) fn new(configuration: GraphConfiguration) -> io::Result<Self> {
        Ok(Self {
            configuration,
            runtime: Runtime::new()?,
            connection: RefCell::new(None),
        })
    }

    pub(crate) fn initialize(&self) -> io::Result<()> {
        self.run(async |connection| {
            connection
                .define(self.configuration.database(), SCHEMA)
                .await
        })
    }

    pub(crate) fn read<T>(
        &self,
        operation: impl AsyncFn(&Transaction) -> Result<T, Box<dyn Error>>,
    ) -> io::Result<T> {
        self.run(async |connection| {
            connection
                .read(self.configuration.database(), &operation)
                .await
        })
    }

    /// The operation may run several times; only its last run is committed.
    pub(crate) fn write<T>(
        &self,
        operation: impl AsyncFn(&Transaction) -> Result<T, Box<dyn Error>>,
    ) -> io::Result<T> {
        self.run(async |connection| {
            connection
                .write(self.configuration.database(), &operation)
                .await
        })
    }

    fn run<T>(
        &self,
        operation: impl AsyncFnOnce(Rc<Connection>) -> Result<T, Box<dyn Error>>,
    ) -> io::Result<T> {
        let result = self.runtime.block_on(async {
            let known = self.connection.borrow().clone();

            let connection = match known {
                Some(connection) => connection,
                None => {
                    let connection = Rc::new(self.configuration.connect().await?);
                    *self.connection.borrow_mut() = Some(connection.clone());
                    connection
                }
            };

            operation(connection).await
        });

        result.map_err(|error| match error.downcast::<io::Error>() {
            Ok(error) => *error,
            Err(error) => {
                // The server failed: the next use opens a new connection.
                *self.connection.borrow_mut() = None;
                io::Error::other(format!("TypeDB: {error}"))
            }
        })
    }
}
