use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

use serde_json::{json, Value};

use bezotcorp_site_filesystem::{Directory, RelativePath};

use crate::collaborators::{Assignment, DirectoryLock, EmploymentState, Identity,
    Persona, ToolState,};
use bezotcorp_common_graph::{
    Collaborator, CollaboratorKind, CollaboratorOperations,
    NodeId, TransactionType,
};
use crate::collaborators::{AssignmentTransition, ContractRegistry};
use crate::graph_configuration::GraphConfiguration;
use crate::invalid_input::invalid_input;

#[derive(Debug)]
pub(crate) struct Registry {
    root: PathBuf,
}

impl Registry {
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn open(root: &Path) -> io::Result<Self> {
        fs::create_dir_all(root)?;

        let root = root.canonicalize()?;

        fs::create_dir_all(root.join("collaborators"))?;

        Ok(Self { root })
    }

    pub(crate) fn register(&self, key: &str) -> io::Result<String> {
        self.register_kind(
            key,
            CollaboratorKind::ArtificialIntelligence,
        )
    }

    pub(crate) fn register_kind(
        &self,
        key: &str,
        kind: CollaboratorKind,
    ) -> io::Result<String> {
        Self::validate_key(key)?;

        let configuration = GraphConfiguration::load()?;

        let runtime = tokio::runtime::Runtime::new()
            .map_err(io::Error::other)?;

        runtime.block_on(async {
            let connection = configuration.connect().await?;

            let transaction = connection.transaction(
                configuration.database(),
                TransactionType::Write,
            )
            .await
            .map_err(|error| io::Error::other(error.to_string()))?;

            let id = CollaboratorOperations::new(&transaction)
                .register(key, kind)
                .await
                .map_err(|error| io::Error::other(error.to_string()))?;

            transaction.commit().await
                .map_err(|error| io::Error::other(error.to_string()))?;

            Ok(id.to_string())
        })
    }

    pub(crate) fn collaborator_id(&self, key: &str) -> io::Result<NodeId> {
        Self::validate_key(key)?;
        Ok(self.load_collaborator(key)?.id())
    }

    pub(crate) fn directory(&self, key: &str) -> io::Result<PathBuf> {
        Self::validate_key(key)?;

        let record = self.load_collaborator(key)?;

        self.personal_directory(record.id())
    }

    pub(crate) fn list(&self) -> io::Result<Value> {
        let records = self.load()?;

        let mut collaborators = Vec::new();
        let mut humans = 0;
        let mut artificial_intelligences = 0;

        for (key, record) in records {
            match record.kind() {
                CollaboratorKind::Human => humans += 1,
                CollaboratorKind::ArtificialIntelligence => {
                    artificial_intelligences += 1;
                }
            }

            collaborators.push(self.describe(&key, &record)?);
        }

        Ok(json!({
            "count": collaborators.len(),
            "counts_by_kind": {
                "human": humans,
                "artificial_intelligence": artificial_intelligences,
            },
            "collaborators": collaborators,
        }))
    }

    pub(crate) fn show(&self, key: &str) -> io::Result<Value> {
        Self::validate_key(key)?;

        let record = self.load_collaborator(key)?;

        self.describe(key, &record)
    }

    fn describe(&self, key: &str, record: &Collaborator) -> io::Result<Value> {
        let directory = self.personal_directory(record.id())?;

        let mut result = json!({
            "id": record.id(),
            "key": key,
            "kind": record.kind(),
            "created_at": record.created_at(),
            "status": "initializing",
        });

        if !directory.try_exists()? {
            return Ok(result);
        }

        let _tool_lock =
            DirectoryLock::tool_administration(&directory)?;

        AssignmentTransition::recover(&directory)?;

        result["contract_registry"] = ContractRegistry::context(
            &directory,
            &bezotcorp_site_common::today_yyyy_mm_dd(),
        )?;

        let storage = Directory::open(&directory)?;
        let assignment_path = RelativePath::new("assignment.json")?;

        if storage.entry_kind(&assignment_path)?.is_some() {
            let assignment = Assignment::load(&directory)?;

            result["organization"] = json!(assignment.organization());

            result["role"] = json!(assignment.role());

            result["profile"] =
                json!(assignment.profile().as_str());

            result["responsibilities"] =
                json!(assignment.profile().responsibilities());

            let tool_state = ToolState::load(
                &directory,
                assignment.profile(),
            )?;

            result["tools"] = json!(
                tool_state.effective_permissions(
                    assignment.profile(),
                )?
            );

            let employment =
                EmploymentState::load(&directory)?;

            result["work_status"] =
                json!(employment.status());
        } else {
            return Ok(result);
        }

        if let Some(identity) = Identity::load(&directory)? {
            if Persona::load(&directory)?.is_some() {
                result["name"] = json!(identity.full_name());
                result["status"] = json!("initialized");
            }
        }

        Ok(result)
    }

    fn personal_directory(&self, id: NodeId) -> io::Result<PathBuf> {
        let parent = self.root.join("collaborators");

        if parent.symlink_metadata()?.file_type().is_symlink() {
            return Err(io::Error::other("Invalid collaborator storage directory"));
        }

        let directory = parent.join(id.to_string());

        match directory.symlink_metadata() {
            Ok(metadata) if !metadata.is_dir() => {
                return Err(io::Error::other("Invalid collaborator directory"));
            }

            Ok(_) => {}

            Err(error) if error.kind() == io::ErrorKind::NotFound => {}

            Err(error) => return Err(error),
        }

        Ok(directory)
    }

    fn load(&self) -> io::Result<BTreeMap<String, Collaborator>> {
        let configuration = GraphConfiguration::load()?;

        let runtime = tokio::runtime::Runtime::new()
            .map_err(io::Error::other)?;

        runtime.block_on(async {
            let connection = configuration.connect().await?;

            let transaction = connection.transaction(
                configuration.database(),
                TransactionType::Read,
            )
            .await
            .map_err(|error| io::Error::other(error.to_string()))?;

            CollaboratorOperations::new(&transaction)
                .list()
                .await
                .map_err(|error| io::Error::other(error.to_string()))
        })
    }

    fn load_collaborator(
        &self,
        key: &str,
    ) -> io::Result<Collaborator> {
        let configuration = GraphConfiguration::load()?;

        let runtime = tokio::runtime::Runtime::new()
            .map_err(io::Error::other)?;

        runtime.block_on(async {
            let connection = configuration.connect().await?;

            let transaction = connection.transaction(
                configuration.database(),
                TransactionType::Read,
            )
            .await
            .map_err(|error| io::Error::other(error.to_string()))?;

            CollaboratorOperations::new(&transaction)
                .read(key)
                .await
                .map_err(|error| io::Error::other(error.to_string()))?
                .ok_or_else(|| io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("Unknown collaborator: {key}"),
                ))
        })
    }

    fn validate_key(key: &str) -> io::Result<()> {
        if key.is_empty()
            || key.len() > 128
            || !key.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_'
            })
        {
            return Err(invalid_input("Invalid collaborator key"));
        }

        Ok(())
    }

}
