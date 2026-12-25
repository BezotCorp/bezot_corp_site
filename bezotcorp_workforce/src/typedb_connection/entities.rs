use std::error::Error;

use crate::typedb_connection::{Connection, TypeqlLiteral};

impl Connection {
    pub(crate) async fn create_organization(
        &self,
        id: &str,
        name: &str,
        created_at: &str,
    ) -> Result<(), Box<dyn Error>> {
        let created_at = TypeqlLiteral::date(created_at)?;
        let created_at = format!("{created_at}T00:00:00Z");

        let query = format!(
            "insert $organization isa organization,              has graph-id {},              has display-name {},              has created-at {};",
            TypeqlLiteral::string(id)?,
            TypeqlLiteral::string(name)?,
            TypeqlLiteral::datetime(&created_at)?,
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
            &[("collaborator-kind", TypeqlLiteral::string(kind)?)],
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
                ("display-name", TypeqlLiteral::string(name)?),
                ("service-kind", TypeqlLiteral::string(kind)?),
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
            &[("display-name", TypeqlLiteral::string(name)?)],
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
            &[("display-name", TypeqlLiteral::string(name)?)],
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
            TypeqlLiteral::string(id)?,
            TypeqlLiteral::string(name)?,
        );

        self.execute_write(&query).await
    }

    async fn insert_entity(
        &self,
        entity_type: &str,
        id: &str,
        created_at: &str,
        attributes: &[(&str, TypeqlLiteral)],
    ) -> Result<(), Box<dyn Error>> {
        let mut query = format!(
            "insert $entity isa {entity_type}, has graph-id {}, has created-at {}",
            TypeqlLiteral::string(id)?,
            TypeqlLiteral::datetime(created_at)?,
        );

        for (attribute, value) in attributes {
            query.push_str(&format!(", has {attribute} {value}"));
        }

        query.push(';');
        self.execute_write(&query).await
    }
}
