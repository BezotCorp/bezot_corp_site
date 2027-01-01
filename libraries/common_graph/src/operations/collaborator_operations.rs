use std::{collections::BTreeMap, error::Error, io};

use serde_json::Value;

use crate::{Collaborator, CollaboratorKind, GraphDocument, NodeId, Transaction, TypeqlLiteral};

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
                )
                .into());
            }

            return Ok(collaborator.id());
        }

        let collaborator = Collaborator::new(kind);

        let identifier = TypeqlLiteral::node(collaborator.id());

        let key = TypeqlLiteral::string(key)?;

        let kind = TypeqlLiteral::string(kind.as_str())?;

        let created_at = TypeqlLiteral::datetime(collaborator.created_at());

        let query = format!(
            "insert $collaborator isa collaborator, \
             has graph-id {identifier}, \
             has collaborator-key {key}, \
             has collaborator-kind {kind}, \
             has created-at {created_at};"
        );

        self.transaction.write(&query).await?;

        Ok(collaborator.id())
    }

    pub async fn read(&self, key: &str) -> Result<Option<Collaborator>, Box<dyn Error>> {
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
            _ => {
                Err(io::Error::new(io::ErrorKind::InvalidData, "Duplicate collaborator key").into())
            }
        }
    }

    /// Resolve an immutable graph identity without relying on a mutable key
    /// supplied by a caller.
    pub async fn read_id(&self, id: NodeId) -> Result<Option<Collaborator>, Box<dyn Error>> {
        let identifier = TypeqlLiteral::node(id);
        let query = format!(
            "match $collaborator isa collaborator, \
             has graph-id {identifier}; \
             {}",
            Self::projection(),
        );

        let documents = self.transaction.documents(&query).await?;
        match documents.as_slice() {
            [] => Ok(None),
            [document] => Ok(Some(Self::decode(document)?)),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Duplicate collaborator identity",
            )
            .into()),
        }
    }

    /// Resolve the unique registered key of an authenticated graph identity.
    pub async fn key(&self, id: NodeId) -> Result<String, Box<dyn Error>> {
        let identifier = TypeqlLiteral::node(id);
        let documents = self
            .transaction
            .documents(&format!(
                "match $collaborator isa collaborator, has graph-id {identifier}; {}",
                Self::projection(),
            ))
            .await?;
        match documents.as_slice() {
            [document] => {
                let key = document.text("key")?;
                Self::validate_key(key)?;
                Ok(key.to_owned())
            }
            [] => {
                Err(io::Error::new(io::ErrorKind::NotFound, "Unknown collaborator identity").into())
            }
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Duplicate collaborator identity",
            )
            .into()),
        }
    }

    pub async fn list(&self) -> Result<BTreeMap<String, Collaborator>, Box<dyn Error>> {
        let query = format!(
            "match $collaborator isa collaborator; {}",
            Self::projection(),
        );

        let documents = self.transaction.documents(&query).await?;

        let mut collaborators = BTreeMap::new();

        for document in documents {
            let key = document.text("key")?.to_string();

            Self::validate_key(&key)?;

            let collaborator = Self::decode(&document)?;

            if collaborators.insert(key, collaborator).is_some() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Duplicate collaborator key",
                )
                .into());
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

    fn decode(document: &GraphDocument) -> Result<Collaborator, Box<dyn Error>> {
        let kind: CollaboratorKind =
            serde_json::from_value(Value::String(document.text("kind")?.to_string()))?;

        Ok(Collaborator::restore(
            document.node_id("id")?,
            document.timestamp("created_at")?,
            kind,
        ))
    }

    fn validate_key(key: &str) -> io::Result<()> {
        if key.is_empty()
            || key.len() > 128
            || !key.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_'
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
