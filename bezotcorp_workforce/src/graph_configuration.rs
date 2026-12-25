use std::{env, io};

use bezotcorp_common_graph::Connection;

use crate::invalid_input::invalid_input;

pub(crate) struct GraphConfiguration {
    address: String,
    database: String,
    username: String,
    password: String,
    tls: bool,
}

impl GraphConfiguration {
    pub(crate) fn load() -> io::Result<Self> {
        let tls = match Self::variable("WORKFORCE_TYPEDB_TLS")?.as_str() {
            "true" => true,
            "false" => false,
            _ => return Err(invalid_input("WORKFORCE_TYPEDB_TLS must be true or false")),
        };

        Ok(Self {
            address: Self::variable("WORKFORCE_TYPEDB_ADDRESS")?,
            database: Self::variable("WORKFORCE_TYPEDB_DATABASE")?,
            username: Self::variable("WORKFORCE_TYPEDB_USERNAME")?,
            password: Self::variable("WORKFORCE_TYPEDB_PASSWORD")?,
            tls,
        })
    }

    pub(crate) fn database(&self) -> &str {
        &self.database
    }

    pub(crate) async fn connect(&self) -> io::Result<Connection> {
        Connection::open(&self.address, &self.username, &self.password, self.tls)
            .await
            .map_err(|error| io::Error::other(format!("Unable to connect to TypeDB: {error}")))
    }

    fn variable(name: &str) -> io::Result<String> {
        env::var(name).map_err(|error| invalid_input(format!("{name}: {error}")))
    }
}
