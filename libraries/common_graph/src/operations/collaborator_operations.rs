use std::{collections::BTreeMap, error::Error, io};

use bezotcorp_site_common::Timestamp;
use serde_json::Value;

use crate::{
    Collaborator, CollaboratorKind, NodeId, Transaction, TypeqlLiteral,
};

pub struct CollaboratorOperations<'a> {
    transaction: &'a Transaction,
}

impl<'a> CollaboratorOperations<'a> {
    pub fn new(transaction: &'a Transaction) -> Self {
        Self { transaction }
    }

    pub async fn register(
        &self,
        key: &str,
        kind: CollaboratorKind,
    ) -> Result<NodeId, Box<dyn Error>> {
        Self::validate_key(key)?;

        if let Some(collaborator) = self.read(key).await? {
            if collaborator.kind() != kind {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Collaborator kind cannot be changed",
                ).into());
            }

            return Ok(collaborator.id());
        }

        let collaborator = Collaborator::new(kind);

        let identifier = TypeqlLiteral::string(
            &collaborator.id().to_string(),
        )?;

        let key = TypeqlLiteral::string(key)?;

        let kind = TypeqlLiteral::string(kind.as_str())?;

        let created_at = TypeqlLiteral::datetime(
            &collaborator.created_at().to_string(),
        )?;

        let query = format!(
            "insert $collaborator isa collaborator, \
             has graph-id {identifier}, \
             has collaborator-key {key}, \
             has collaborator-kind {kind}, \
             has created-at {created_at};"
        );

        self.transaction.execute(&query).await?;

        Ok(collaborator.id())
    }

    pub async fn read(
        &self,
        key: &str,
    ) -> Result<Option<Collaborator>, Box<dyn Error>> {
        Self::validate_key(key)?;

        let key = TypeqlLiteral::string(key)?;

        let query = format!(
            "match $collaborator isa collaborator, \
             has collaborator-key {key}; \
             {}",
            Self::projection(),
        );

        let documents = self.transaction.documents(&query).await?;

        match documents.as_slice() {
            [] => Ok(None),
            [document] => Ok(Some(Self::decode(document)?)),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Duplicate collaborator key",
            ).into()),
        }
    }

    pub async fn list(
        &self,
    ) -> Result<BTreeMap<String, Collaborator>, Box<dyn Error>> {
        let query = format!(
            "match $collaborator isa collaborator; {}",
            Self::projection(),
        );

        let documents = self.transaction.documents(&query).await?;

        let mut collaborators = BTreeMap::new();

        for document in documents {
            let key = Self::field(&document, "key")?.to_string();

            Self::validate_key(&key)?;

            let collaborator = Self::decode(&document)?;

            if collaborators.insert(key, collaborator).is_some() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Duplicate collaborator key",
                ).into());
            }
        }

        Ok(collaborators)
    }

    fn projection() -> &'static str {
        "fetch { \
            \"id\": $collaborator.graph-id, \
            \"key\": $collaborator.collaborator-key, \
            \"kind\": $collaborator.collaborator-kind, \
            \"created_at\": $collaborator.created-at \
        };"
    }

    fn field<'b>(
        document: &'b Value,
        name: &str,
    ) -> io::Result<&'b str> {
        document.get(name)
            .and_then(Value::as_str)
            .ok_or_else(|| io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Invalid collaborator field: {name}"),
            ))
    }

    fn decode(
        document: &Value,
    ) -> Result<Collaborator, Box<dyn Error>> {
        let id = NodeId::parse(Self::field(document, "id")?)?;

        let kind: CollaboratorKind = serde_json::from_value(
            Value::String(Self::field(document, "kind")?.to_string()),
        )?;

        let created_at: Timestamp = serde_json::from_value(
            Value::String(
                Self::field(document, "created_at")?.to_string(),
            ),
        )?;

        Ok(Collaborator::restore(id, created_at, kind))
    }

    fn validate_key(key: &str) -> io::Result<()> {
        if key.is_empty()
            || key.len() > 128
            || !key.bytes().all(|byte| {
                byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || byte == b'-'
                    || byte == b'_'
            })
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid collaborator key",
            ));
        }

        Ok(())
    }
}
