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

    pub(crate) async fn create_contract(
        &self,
        id: &str,
        organization_id: &str,
        collaborator_id: &str,
        starts_at: &str,
        ends_at: Option<&str>,
        terms: &str,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        let end = ends_at
            .map(Self::date_literal)
            .transpose()?
            .map(|value| format!(", has ends-at {value}"))
            .unwrap_or_default();

        let query = format!(
            "match $organization isa organization, has graph-id {},              $collaborator isa collaborator, has graph-id {};              insert $contract (organization: $organization, collaborator: $collaborator)              isa contract, has graph-id {}, has created-at {}, has starts-at {},              has contract-terms {}{};",
            Self::string_literal(organization_id)?,
            Self::string_literal(collaborator_id)?,
            Self::string_literal(id)?,
            Self::datetime_literal(created_at)?,
            Self::date_literal(starts_at)?,
            Self::string_literal(terms)?,
            end,
        );

        self.write_query(&query).await
    }

    pub(crate) async fn record_contract_decision(
        &self,
        id: &str,
        contract_id: &str,
        decision_date: &str,
        sequence: i64,
        status: &str,
        reason: &str,
    ) -> Result<(), Box<dyn Error>> {
        let status = match status {
            "proposed" | "accepted" | "refused" | "suspended" | "terminated" => status,
            _ => return Err("invalid contract status".into()),
        };

        if sequence < 0 {
            return Err("decision sequence must be non-negative".into());
        }

        let query = format!(
            "match $contract isa contract, has graph-id {};              insert $decision (contract: $contract) isa contract-decision,              has graph-id {}, has decision-date {}, has decision-sequence {},              has contract-status {}, has decision-reason {};",
            Self::string_literal(contract_id)?,
            Self::string_literal(id)?,
            Self::date_literal(decision_date)?,
            sequence,
            Self::string_literal(status)?,
            Self::string_literal(reason)?,
        );

        self.write_query(&query).await
    }

    pub(crate) async fn assign_contract_target(
        &self,
        id: &str,
        contract_id: &str,
        target_type: &str,
        target_id: &str,
        starts_at: &str,
        ends_at: Option<&str>,
        attributed_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        let target_type = match target_type {
            "position" | "responsibility" => target_type,
            _ => return Err("contract target must be position or responsibility".into()),
        };

        let end = ends_at
            .map(Self::date_literal)
            .transpose()?
            .map(|value| format!(", has ends-at {value}"))
            .unwrap_or_default();

        let query = format!(
            "match $contract isa contract, has graph-id {},              $target isa {target_type}, has graph-id {};              insert $assignment (contract: $contract, target: $target)              isa contract-assignment, has graph-id {}, has starts-at {},              has attributed-at {}{};",
            Self::string_literal(contract_id)?,
            Self::string_literal(target_id)?,
            Self::string_literal(id)?,
            Self::date_literal(starts_at)?,
            Self::date_literal(attributed_at)?,
            end,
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

    fn date_literal(value: &str) -> Result<&str, Box<dyn Error>> {
        if value.len() != 10
            || !value.chars().enumerate().all(|(index, character)| {
                if matches!(index, 4 | 7) {
                    character == '-'
                } else {
                    character.is_ascii_digit()
                }
            })
        {
            return Err("Invalid date literal".into());
        }

        Ok(value)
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
