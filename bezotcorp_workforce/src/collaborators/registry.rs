use std::{
    cell::OnceCell,
    fs, io,
    path::{Path, PathBuf},
};

use bezotcorp_common_graph::{
    AuthorizationOperations, Collaborator, CollaboratorKind, CollaboratorOperations, Contract,
    ContractOperations, HierarchyOperations, NodeId, OrganizationOperations,
    OrganizationalOperations,
};
use bezotcorp_site_common::{Timestamp, today_yyyy_mm_dd};
use serde_json::{Value, json};

use crate::administration::Administration;
use crate::collaborators::{
    AccessSnapshot, ContractRegistry, EmploymentState, Identity, Persona, ProfessionalContext,
};
use crate::graph::Graph;
use crate::graph_configuration::GraphConfiguration;
use crate::invalid_input::invalid_input;

/// Collaborators known to the graph and their personal directories, named
/// after their graph identity.
pub(crate) struct Registry {
    root: PathBuf,
    graph: OnceCell<Graph>,
}

impl Registry {
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn open(root: &Path) -> io::Result<Self> {
        fs::create_dir_all(root)?;

        let root = root.canonicalize()?;

        fs::create_dir_all(root.join("collaborators"))?;

        Ok(Self {
            root,
            graph: OnceCell::new(),
        })
    }

    /// The graph is only configured when something needs it.
    pub(crate) fn graph(&self) -> io::Result<&Graph> {
        if let Some(graph) = self.graph.get() {
            return Ok(graph);
        }

        let graph = Graph::new(GraphConfiguration::load()?)?;

        Ok(self.graph.get_or_init(|| graph))
    }

    pub(crate) fn register_kind(&self, key: &str, kind: CollaboratorKind) -> io::Result<NodeId> {
        Self::validate_key(key)?;

        let human = kind == CollaboratorKind::Human;
        let id = self.graph()?.write(async |transaction| {
            CollaboratorOperations::new(transaction)
                .register(key, kind)
                .await
        })?;

        // Human participants do not require a generated identity or persona
        // in order to receive work or communicate.
        if human {
            let directory = self.personal_directory(id)?;
            fs::create_dir_all(&directory)?;
            let _lock = crate::collaborators::DirectoryLock::session(&directory)?;
            EmploymentState::initialize(&directory)?;
        }

        Ok(id)
    }

    pub(crate) fn collaborator_id(&self, key: &str) -> io::Result<NodeId> {
        Ok(self.load_collaborator(key)?.id())
    }

    pub(crate) fn directory(&self, key: &str) -> io::Result<PathBuf> {
        self.personal_directory(self.collaborator_id(key)?)
    }

    /// Directory of an authenticated, initialized individual, independent of
    /// organizational membership and collaborator kind.
    pub(crate) fn individual_directory(&self, id: NodeId) -> io::Result<PathBuf> {
        let collaborator = self
            .graph()?
            .read(async |transaction| CollaboratorOperations::new(transaction).read_id(id).await)?
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Unknown individual identity",
                )
            })?;
        let directory = self.personal_directory(id)?;
        if !Self::is_initialized(&directory, collaborator.kind())? {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "Individual is not initialized",
            ));
        }
        Ok(directory)
    }

    /// Directory of an initialized artificial collaborator: the only ones
    /// Workforce runs sessions for.
    pub(crate) fn worker_directory(&self, key: &str) -> io::Result<PathBuf> {
        let collaborator = self.load_collaborator(key)?;

        if collaborator.kind() != CollaboratorKind::ArtificialIntelligence {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Autonomous sessions require an artificial collaborator",
            ));
        }

        self.initialized_directory(key, collaborator.id(), collaborator.kind())
    }

    /// Organizational resources: messages, HR records, drafts, forge accounts
    /// and other professional records. Personal cognitive state is not stored here.
    pub(crate) fn professional_directory(
        &self,
        key: &str,
        organization: NodeId,
    ) -> io::Result<PathBuf> {
        let directory = self.directory(key)?;

        if !directory.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Collaborator is not initialized: {key}"),
            ));
        }

        self.graph()?.read(async |transaction| {
            OrganizationOperations::new(transaction)
                .read(organization)
                .await
        })?;

        Self::partition(&directory, organization)
    }

    /// Professional directory of a collaborator who can be written to or
    /// given work in the organization: they must belong to it.
    pub(crate) fn colleague_directory(
        &self,
        key: &str,
        organization: NodeId,
    ) -> io::Result<PathBuf> {
        let collaborator = self.load_collaborator(key)?;

        if !AccessSnapshot::load(self.graph()?, organization, collaborator.id())?.is_member() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Not a collaborator of this organization: {key}"),
            ));
        }

        Self::partition(
            &self.initialized_directory(key, collaborator.id(), collaborator.kind())?,
            organization,
        )
    }

    /// Resolve a current graph tool permission before opening a professional
    /// directory. The trusted CLI, authenticated clients and model sessions
    /// use this same actor/organization boundary for everyday operations.
    pub(crate) fn authorized_directory(
        &self,
        key: &str,
        organization: NodeId,
        permission: &str,
    ) -> io::Result<PathBuf> {
        let collaborator = self.load_collaborator(key)?;
        let access = AccessSnapshot::load(self.graph()?, organization, collaborator.id())?;
        if !access.effective().iter().any(|name| name == permission) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Professional operation not authorized",
            ));
        }
        Self::partition(
            &self.initialized_directory(key, collaborator.id(), collaborator.kind())?,
            organization,
        )
    }

    /// Part of a directory reserved for one organization, known to exist.
    pub(crate) fn partition(parent: &Path, organization: NodeId) -> io::Result<PathBuf> {
        let organizations = parent.join("organizations");
        let directory = organizations.join(organization.to_string());

        for path in [&organizations, &directory] {
            match fs::create_dir(path) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
            if !path.symlink_metadata()?.is_dir() {
                return Err(io::Error::other("Invalid organization storage directory"));
            }
        }

        Ok(directory)
    }

    /// What holding a position of an organization means.
    pub(crate) fn position(
        &self,
        organization: NodeId,
        position: NodeId,
    ) -> io::Result<ProfessionalContext> {
        self.graph()?.read(async |transaction| {
            let structure = OrganizationalOperations::new(transaction);
            let description = OrganizationOperations::new(transaction)
                .read(organization)
                .await?;
            let name = structure.position_name(organization, position).await?;
            let text = |value: &Value| value["name"].as_str().unwrap_or_default().to_string();

            Ok(ProfessionalContext::new(
                text(&description),
                vec![name],
                structure
                    .responsibilities(position)
                    .await?
                    .iter()
                    .map(text)
                    .collect(),
            ))
        })
    }

    /// Initialized collaborators of one organization, as they appear there.
    pub(crate) fn colleagues(&self, organization: NodeId) -> io::Result<Vec<Value>> {
        let (mut accesses, records, mut reporting) = self.graph()?.read(async |transaction| {
            let date = Administration::today()?;
            let accesses = AuthorizationOperations::new(transaction)
                .resolve(Some(organization), None, &date, Timestamp::now())
                .await?;
            let records = CollaboratorOperations::new(transaction).list().await?;
            let reporting = HierarchyOperations::new(transaction)
                .reporting(organization, None, &date)
                .await?;
            Ok((accesses, records, reporting))
        })?;

        accesses.sort_by(|left, right| left.collaborator().cmp(right.collaborator()));

        let mut colleagues = Vec::new();

        for access in &accesses {
            let directory = self.personal_directory(access.collaborator_id())?;

            let collaborator = records
                .get(access.collaborator())
                .filter(|record| record.id() == access.collaborator_id())
                .ok_or_else(|| {
                    io::Error::other("Inconsistent collaborator identity in authorization snapshot")
                })?;
            if !Self::is_initialized(&directory, collaborator.kind())? {
                continue;
            }

            colleagues.push(json!({
                "key": access.collaborator(),
                "name": Identity::load(&directory)?.map(|identity| identity.full_name()).unwrap_or_else(|| access.collaborator().to_string()),
                "professional": ProfessionalContext::from_access(access)
                    .with_reporting(reporting.remove(&access.collaborator_id()).unwrap_or_default()),
                "work_status": EmploymentState::load(&directory)?.status(),
            }));
        }

        Ok(colleagues)
    }

    pub(crate) fn list(&self) -> io::Result<Value> {
        let (records, mut access, contracts) = self.graph()?.read(async |transaction| {
            Ok((
                CollaboratorOperations::new(transaction).list().await?,
                AccessSnapshot::load_all(transaction, None, None).await?,
                ContractOperations::new(transaction).list(None).await?,
            ))
        })?;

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

            let access = access.remove(&record.id()).unwrap_or_default();

            collaborators.push(self.describe(&key, &record, &access, &contracts)?);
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
        let record = self.load_collaborator(key)?;

        let (mut access, contracts) = self.graph()?.read(async |transaction| {
            Ok((
                AccessSnapshot::load_all(transaction, None, Some(record.id())).await?,
                ContractOperations::new(transaction)
                    .list(Some(record.id()))
                    .await?,
            ))
        })?;

        let access = access.remove(&record.id()).unwrap_or_default();

        self.describe(key, &record, &access, &contracts)
    }

    fn describe(
        &self,
        key: &str,
        record: &Collaborator,
        access: &[AccessSnapshot],
        contracts: &[Contract],
    ) -> io::Result<Value> {
        let directory = self.personal_directory(record.id())?;

        let mut result = json!({
            "id": record.id(),
            "key": key,
            "kind": record.kind(),
            "created_at": record.created_at(),
            "status": "initializing",
            "organizations": access
                .iter()
                .map(|access| json!({
                    "id": access.organization_id(),
                    "professional": access.professional(),
                    "tools": access.effective(),
                }))
                .collect::<Vec<_>>(),
            "contract_registry": ContractRegistry::summary(
                contracts
                    .iter()
                    .filter(|contract| contract.collaborator_id() == record.id()),
                &today_yyyy_mm_dd(),
            )?,
        });

        if Self::is_initialized(&directory, record.kind())? {
            if let Some(identity) = Identity::load(&directory)? {
                result["name"] = json!(identity.full_name());
            }

            result["work_status"] = json!(EmploymentState::load(&directory)?.status());
            result["status"] = json!("initialized");
        }

        Ok(result)
    }

    fn initialized_directory(
        &self,
        key: &str,
        collaborator: NodeId,
        kind: CollaboratorKind,
    ) -> io::Result<PathBuf> {
        let directory = self.personal_directory(collaborator)?;

        if Self::is_initialized(&directory, kind)? {
            return Ok(directory);
        }

        Err(io::Error::other(format!(
            "Collaborator is not initialized: {key}"
        )))
    }

    fn is_initialized(directory: &Path, kind: CollaboratorKind) -> io::Result<bool> {
        if !directory.try_exists()? || !directory.join("employment-state.json").try_exists()? {
            return Ok(false);
        }

        EmploymentState::load(directory)?;
        if kind == CollaboratorKind::Human {
            return Ok(true);
        }

        Ok(Identity::load(directory)?.is_some() && Persona::load(directory)?.is_some())
    }

    pub(crate) fn personal_directory(&self, id: NodeId) -> io::Result<PathBuf> {
        let parent = self.root.join("collaborators");

        if parent.symlink_metadata()?.file_type().is_symlink() {
            return Err(io::Error::other("Invalid collaborator storage directory"));
        }

        let directory = parent.join(id.to_string());

        match directory.symlink_metadata() {
            Ok(metadata) if !metadata.is_dir() => {
                Err(io::Error::other("Invalid collaborator directory"))
            }
            Ok(_) => Ok(directory),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(directory),
            Err(error) => Err(error),
        }
    }

    fn load_collaborator(&self, key: &str) -> io::Result<Collaborator> {
        Self::validate_key(key)?;

        self.graph()?
            .read(async |transaction| CollaboratorOperations::new(transaction).read(key).await)?
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("Unknown collaborator: {key}"),
                )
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
