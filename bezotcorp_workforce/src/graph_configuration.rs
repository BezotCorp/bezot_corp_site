use std::{env, io};

use bezotcorp_common_graph::Connection;

pub(crate) struct GraphConfiguration {
    address: String,
    database: String,
    username: String,
    password: String,
    tls: bool,
}

impl GraphConfiguration {
    pub(crate) fn load() -> io::Result<Self> {
        let address = env::var("WORKFORCE_TYPEDB_ADDRESS")
            .map_err(io::Error::other)?;

        let database = env::var("WORKFORCE_TYPEDB_DATABASE")
            .map_err(io::Error::other)?;

        let username = env::var("WORKFORCE_TYPEDB_USERNAME")
            .map_err(io::Error::other)?;

        let password = env::var("WORKFORCE_TYPEDB_PASSWORD")
            .map_err(io::Error::other)?;

        let tls = match env::var("WORKFORCE_TYPEDB_TLS")
            .map_err(io::Error::other)?
            .as_str()
        {
            "true" => true,
            "false" => false,
            _ => return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "WORKFORCE_TYPEDB_TLS must be true or false",
            )),
        };

        Ok(Self {
            address,
            database,
            username,
            password,
            tls,
        })
    }

    pub(crate) fn database(&self) -> &str {
        &self.database
    }

    pub(crate) async fn connect(&self) -> io::Result<Connection> {
        Connection::open(
            &self.address,
            &self.username,
            &self.password,
            self.tls,
        )
        .await
        .map_err(|error| io::Error::other(error.to_string()))
    }
}
