use std::io;

use bezotcorp_common_graph::{AuthorizationOperations, EdgeId, NodeId, OrganizationalOperations, TransactionType};
use bezotcorp_site_common::{CalendarDate, Timestamp, today_yyyy_mm_dd};
use serde_json::{Value, json};

use crate::cli_options::CliOptions;
use crate::graph_configuration::GraphConfiguration;

pub(crate) struct GraphAdministration;

impl GraphAdministration {
    pub(crate) fn run(options: &CliOptions<'_>) -> io::Result<Value> {
        let operation = options.required("--operation")?;
        let person = match operation.as_str() {
            "effective" | "revoke" | "suspend" | "restore" | "assign-position" | "assign-responsibility" | "assign-permission" => Some(options.registry()?.collaborator_id(&options.required("--collaborator")?)?),
            _ => None,
        };
        let configuration = GraphConfiguration::load()?;
        let runtime = tokio::runtime::Runtime::new()?;
        runtime.block_on(async {
            let connection = configuration.connect().await?;
            let read = operation == "effective";
            let transaction = connection.transaction(
                configuration.database(),
                if read { TransactionType::Read } else { TransactionType::Write },
            ).await.map_err(|error| io::Error::other(error.to_string()))?;
            let result = Self::execute(options, &operation, &transaction, person)
                .await.map_err(|error| io::Error::other(error.to_string()))?;
            if !read {
                transaction.commit().await.map_err(|error| io::Error::other(error.to_string()))?;
            }
            Ok(result)
        })
    }

    async fn execute(
        options: &CliOptions<'_>, operation: &str,
        transaction: &bezotcorp_common_graph::Transaction, person: Option<NodeId>,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        let organization = OrganizationalOperations::new(transaction);
        let access = AuthorizationOperations::new(transaction);
        let node = |name| -> io::Result<NodeId> { NodeId::parse(&options.required(name)?) };
        let edge = |name| -> io::Result<EdgeId> { EdgeId::parse(&options.required(name)?) };
        match operation {
            "create-service" => Ok(json!({"id": organization.create_service(&options.required("--name")?, &options.required("--kind")?).await?})),
            "create-position" => Ok(json!({"id": organization.create_position(&options.required("--name")?).await?})),
            "create-responsibility" => Ok(json!({"id": organization.create_responsibility(&options.required("--name")?).await?})),
            "create-permission" => Ok(json!({"id": organization.create_permission(&options.required("--name")?).await?})),
            "attach-service" => Ok(json!({"id": organization.attach_service(node("--organization-id")?, node("--service-id")?).await?})),
            "attach-position" => Ok(json!({"id": organization.attach_position(node("--service-id")?, node("--position-id")?).await?})),
            "attach-responsibility" => Ok(json!({"id": organization.attach_responsibility(node("--position-id")?, node("--responsibility-id")?).await?})),
            "attach-permission" => Ok(json!({"id": organization.attach_permission(node("--responsibility-id")?, node("--permission-id")?).await?})),
            _ => {
                let org = node("--organization-id")?;
                let person = person.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Unknown graph administration operation"))?;
                let today = CalendarDate::parse(&today_yyyy_mm_dd())?;
                match operation {
                    "effective" => Ok(json!({"permissions": access.effective_permissions(org, person, &today, Timestamp::now()).await?})),
                    "revoke" => {
                        access.revoke_assignment(org, person, edge("--id")?, &today, &options.required("--reason")?).await?;
                        Ok(json!({"revoked": true}))
                    }
                    "suspend" => {
                        let permission = options.optional("--permission-id").map(|id| NodeId::parse(&id)).transpose()?;
                        Ok(json!({"id": access.suspend(org, person, permission, &options.required("--reason")?).await?}))
                    }
                    "restore" => {
                        access.restore_access(org, person, edge("--id")?).await?;
                        Ok(json!({"restored": true}))
                    }
                    "assign-position" | "assign-responsibility" | "assign-permission" => {
                        let starts = options.optional("--starts-at").map(|date| CalendarDate::parse(&date)).transpose()?.unwrap_or_else(|| today.clone());
                        let ends = options.optional("--ends-at").map(|date| CalendarDate::parse(&date)).transpose()?;
                        let id = match operation {
                            "assign-position" => access.assign_position(org, person, node("--position-id")?, &starts, ends.as_ref(), &today).await?,
                            "assign-responsibility" => access.assign_responsibility(org, person, node("--responsibility-id")?, &starts, ends.as_ref(), &today).await?,
                            _ => access.assign_permission(org, person, node("--permission-id")?, &starts, ends.as_ref(), &today).await?,
                        };
                        Ok(json!({"id": id}))
                    }
                    _ => Err(io::Error::new(io::ErrorKind::InvalidInput, "Unknown graph administration operation").into()),
                }
            }
        }
    }
}
