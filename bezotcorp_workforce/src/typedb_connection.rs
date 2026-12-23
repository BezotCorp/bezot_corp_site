use std::{env, error::Error};

use futures_util::TryStreamExt;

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

    fn string_literal(value: &str) -> Result<String, Box<dyn Error>> {
        if value.chars().any(char::is_control) {
            return Err("Control characters are not supported".into());
        }

        let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
        Ok(format!("\"{escaped}\""))
    }

    fn datetime_literal(value: &str) -> Result<&str, Box<dyn Error>> {
        if value.is_empty()
            || !value.chars().all(|character| {
                character.is_ascii_digit()
                    || matches!(character, '-' | '+' | ':' | '.' | 'T' | 'Z')
            })
        {
            return Err("Invalid datetime literal".into());
        }

        Ok(value)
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

    pub(crate) async fn create_organization(
        &self,
        id: &str,
        name: &str,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        let query = format!(
            "insert $organization isa organization,              has graph-id {},              has display-name {},              has created-at {};",
            Self::string_literal(id)?,
            Self::string_literal(name)?,
            Self::datetime_literal(created_at)?,
        );

        self.execute_write(&query).await
    }

    pub(crate) async fn create_collaborator(
        &self,
        id: &str,
        kind: &str,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        let kind = match kind {
            "human" | "artificial_intelligence" => kind,
            _ => return Err("Invalid collaborator kind".into()),
        };

        self.insert_entity(
            "collaborator",
            id,
            created_at,
            &[("collaborator-kind", Self::string_literal(kind)?)],
        )
        .await
    }

    pub(crate) async fn create_service(
        &self,
        id: &str,
        name: &str,
        kind: &str,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        self.insert_entity(
            "service",
            id,
            created_at,
            &[
                ("display-name", Self::string_literal(name)?),
                ("service-kind", Self::string_literal(kind)?),
            ],
        )
        .await
    }

    pub(crate) async fn create_position(
        &self,
        id: &str,
        name: &str,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        self.insert_entity(
            "position",
            id,
            created_at,
            &[("display-name", Self::string_literal(name)?)],
        )
        .await
    }

    pub(crate) async fn create_responsibility(
        &self,
        id: &str,
        name: &str,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        self.insert_entity(
            "responsibility",
            id,
            created_at,
            &[("display-name", Self::string_literal(name)?)],
        )
        .await
    }

    pub(crate) async fn rename_organization(
        &self,
        id: &str,
        name: &str,
    ) -> Result<(), Box<dyn Error>> {
        let query = format!(
            "match $organization isa organization,              has graph-id {},              has display-name $previous;              delete has $previous of $organization;              insert $organization has display-name {};",
            Self::string_literal(id)?,
            Self::string_literal(name)?,
        );

        self.execute_write(&query).await
    }

    async fn insert_entity(
        &self,
        entity_type: &str,
        id: &str,
        created_at: &str,
        attributes: &[(&str, String)],
    ) -> Result<(), Box<dyn Error>> {
        let mut query = format!(
            "insert $entity isa {entity_type}, has graph-id {}, has created-at {}",
            Self::string_literal(id)?,
            Self::datetime_literal(created_at)?,
        );

        for (attribute, value) in attributes {
            query.push_str(&format!(", has {attribute} {value}"));
        }

        query.push(';');
        self.execute_write(&query).await
    }

    pub(crate) async fn execute_read_documents(
        &self,
        query: &str,
    ) -> Result<Vec<String>, Box<dyn Error>> {
        let transaction = self
            .driver
            .transaction(&self.database, TransactionType::Read)
            .await?;

        let documents = transaction
            .query(query)
            .await?
            .into_documents()
            .try_collect::<Vec<_>>()
            .await?;

        Ok(documents
            .into_iter()
            .map(|document| document.into_json().to_string())
            .collect())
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
