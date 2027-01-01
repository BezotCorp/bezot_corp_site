use std::{fs, io, os::unix::fs::MetadataExt, path::PathBuf};

use bezotcorp_common_graph::{CollaboratorOperations, NodeId};
use serde_json::{Value, json};

use crate::cli_options::CliOptions;
use crate::collaborators::{CommunicationOperations, ProfessionalSelfService, Registry};
use crate::direct_contact::{
    Transport,
    authentication::Authentication,
    document::Document,
    document_page::DocumentPage,
    governance::{Governance, GovernanceData, GovernanceOperation},
    notification_delivery::NotificationDelivery,
    operation::Operation,
    request::Request,
    storage::Storage,
};
use crate::tools::ToolCatalog;

/// A trusted operator starts the endpoint under a dedicated service account.
/// Client requests cannot choose the issuer, direction, graph or storage.
pub(crate) struct Service {
    registry: Registry,
    direction: NodeId,
    authentication: Authentication,
    storage: Storage,
    governance: GovernanceData,
    delivery: NotificationDelivery,
}

impl Service {
    pub(crate) fn run(options: &CliOptions) -> io::Result<()> {
        let registry = options.registry()?;
        let storage_path = PathBuf::from(options.required("--private-root")?);
        let socket = PathBuf::from(options.required("--socket")?);
        let public_key = PathBuf::from(options.required("--verification-key")?);
        let direction = registry.collaborator_id(&options.required("--direction")?)?;

        if storage_path.starts_with(registry.root()) || registry.root().starts_with(&storage_path) {
            return Err(io::Error::other(
                "Direct contact storage must be outside the Workforce registry",
            ));
        }
        let storage_owner = storage_path.symlink_metadata()?.uid();
        if storage_owner == 0 || storage_owner == registry.root().symlink_metadata()?.uid() {
            return Err(io::Error::other(
                "Direct contact requires a separate non-root service account",
            ));
        }
        let storage = Storage::open(&storage_path)?;
        let governance = GovernanceData::open(&storage)?;
        let delivery = NotificationDelivery::open(&storage)?;
        let socket_parent = socket
            .parent()
            .ok_or_else(|| io::Error::other("Missing socket directory"))?;
        Storage::require_directory(socket_parent, storage.owner())?;
        if socket_parent.starts_with(&storage_path) || storage_path.starts_with(socket_parent) {
            return Err(io::Error::other(
                "Use a separate directory for the direct contact socket",
            ));
        }
        if socket_parent.symlink_metadata()?.uid() != storage.owner() {
            return Err(io::Error::other(
                "Socket directory must be owned by the service account",
            ));
        }
        Storage::require_file(&public_key, storage.owner(), false)?;
        if public_key.metadata()?.len() > 16384 {
            return Err(io::Error::other(
                "Direct contact verification key too large",
            ));
        }

        let authentication = Authentication::new(
            &fs::read(public_key)?,
            &options.required("--issuer")?,
            &options.required("--audience")?,
        )?;

        let mut service = Self {
            registry,
            direction,
            authentication,
            storage,
            governance,
            delivery,
        };
        Transport::serve(&socket, |request| service.execute(request))
    }

    fn notification_stamps(&self, actor: NodeId) -> io::Result<[Option<u64>; 2]> {
        let contact = self.storage.notification_stamp(actor, self.direction);
        let cases = Governance::notification_stamp(
            &self.governance,
            &self.registry,
            self.direction,
            actor,
        )?;
        Ok([contact, cases])
    }

    fn execute(&mut self, request: Request) -> io::Result<Value> {
        let actor = self
            .authentication
            .authenticate(&self.registry, &request.token)?;
        if request
            .expected_actor
            .is_some_and(|expected| expected != actor)
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Authenticated identity mismatch",
            ));
        }
        match request.operation {
            Operation::NotificationStamp => Ok(json!(self.notification_stamps(actor)?)),
            Operation::OfferNotificationDelivery => {
                let stamps = self.notification_stamps(actor)?;
                Ok(json!(self.delivery.offer(actor, stamps)?))
            }
            Operation::CompleteNotificationDelivery { ticket, success } => {
                self.delivery.complete(actor, &ticket, success)?;
                Ok(Value::Null)
            }
            Operation::ReadDocumentPage {
                document,
                offset,
                stamp,
            } => {
                let value = match document {
                    Document::DirectContact { id } => {
                        self.storage
                            .execute(actor, self.direction, Operation::Read { id })?
                    }
                    Document::Case { id } => Governance::execute(
                        &mut self.governance,
                        &self.registry,
                        self.direction,
                        actor,
                        GovernanceOperation::ReadCase { id },
                    )?,
                    Document::Regulation { id } => Governance::execute(
                        &mut self.governance,
                        &self.registry,
                        self.direction,
                        actor,
                        GovernanceOperation::ReadRegulation { id },
                    )?,
                };
                DocumentPage::read(&value, offset, stamp.as_deref())
            }
            Operation::Governance { operation } => Governance::execute(
                &mut self.governance,
                &self.registry,
                self.direction,
                actor,
                operation,
            ),
            Operation::Individual { operation } => operation.execute(&self.registry, actor),
            Operation::Professional {
                organization,
                operation,
            } => {
                let key = self.registry.graph()?.read(async |transaction| {
                    CollaboratorOperations::new(transaction).key(actor).await
                })?;
                let action = serde_json::to_value(operation).map_err(io::Error::other)?;
                if action["type"]
                    .as_str()
                    .is_some_and(ToolCatalog::is_professional_self_service)
                {
                    ProfessionalSelfService::new(&self.registry, organization)
                        .execute(&key, &action)
                } else {
                    CommunicationOperations::new(&self.registry, organization)
                        .execute(&key, &action)
                }
            }
            operation => self.storage.execute(actor, self.direction, operation),
        }
    }
}
