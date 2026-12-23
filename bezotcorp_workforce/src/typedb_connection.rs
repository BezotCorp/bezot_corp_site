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
            Addresses::try_from_address_str(address.as_str())?,
            Credentials::new(&username, &password),
            DriverOptions::new(tls),
        )
        .await?;

        Ok(Self { driver, database })
    }

    pub(crate) async fn create_organization(
        &self,
        id: &str,
        name: &str,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        self.insert_entity(
            "organization",
            id,
            created_at,
            &[("display-name", Self::string_literal(name)?)],
        )
        .await
    }

    pub(crate) async fn create_collaborator(
        &self,
        id: &str,
        kind: &str,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        let kind = match kind {
            "human" | "artificial_intelligence" => kind,
            _ => return Err("collaborator kind must be human or artificial_intelligence".into()),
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

    pub(crate) async fn assign_position_responsibility(
        &self,
        position_id: &str,
        responsibility_id: &str,
    ) -> Result<(), Box<dyn Error>> {
        let query = format!(
            "match $position isa position, has graph-id {},              $responsibility isa responsibility, has graph-id {};              insert $assignment (position: $position, responsibility: $responsibility) isa position-responsibility;",
            Self::string_literal(position_id)?,
            Self::string_literal(responsibility_id)?,
        );

        self.write_query(&query).await
    }

    pub(crate) async fn rename_organization(
        &self,
        id: &str,
        name: &str,
    ) -> Result<(), Box<dyn Error>> {
        let query = format!(
            "match $organization isa organization, has graph-id {},              has display-name $previous;              delete has $previous of $organization;              insert $organization has display-name {};",
            Self::string_literal(id)?,
            Self::string_literal(name)?,
        );

        self.write_query(&query).await
    }

    async fn insert_entity(
        &self,
        entity_type: &str,
        id: &str,
        created_at: &str,
        attributes: &[(&str, String)],
    ) -> Result<(), Box<dyn Error>> {
        let mut query = format!(
            "insert $entity isa {entity_type}, has graph-id {}, has created-at {};",
            Self::string_literal(id)?,
            Self::datetime_literal(created_at)?,
        );

        for (attribute, value) in attributes {
            query.push_str(&format!(" insert $entity has {attribute} {value};"));
        }

        self.write_query(&query).await
    }

    async fn write_query(&self, query: &str) -> Result<(), Box<dyn Error>> {
        let transaction = self
            .driver
            .transaction(&self.database, TransactionType::Write)
            .await?;

        transaction.query(query).await?;
        transaction.commit().await?;
        Ok(())
    }

    fn string_literal(value: &str) -> Result<String, Box<dyn Error>> {
        if value.chars().any(char::is_control) {
            return Err("Control characters are not supported".into());
        }

        let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
        Ok(format!("\\"{escaped}\\""))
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
}
