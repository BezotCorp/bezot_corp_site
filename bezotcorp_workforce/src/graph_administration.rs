use std::{error::Error, io};

use bezotcorp_common_graph::{
    AdministrativeAct, AssignmentKind, AssignmentOperations, AuthorizationOperations,
    DecisionOperations, EdgeId, HierarchyOperations, NodeId, OrganizationalOperations,
    SuspensionOperations, Transaction,
};
use bezotcorp_site_common::CalendarDate;
use serde_json::{Value, json};

use crate::{
    administration::Administration,
    cli_options::CliOptions,
    collaborators::{OrganizationCatalog, Registry, ToolAdministration},
    invalid_input::invalid_input,
};

/// The `graph-administration` command: structure of an organization and
/// rights of its collaborators.
pub(crate) struct GraphAdministration<'a> {
    options: &'a CliOptions<'a>,
    registry: Registry,
    organization: NodeId,
}

impl<'a> GraphAdministration<'a> {
    pub(crate) fn run(options: &'a CliOptions<'a>) -> io::Result<Value> {
        let operation = options.required("--operation")?;

        if options.has("--date")
            && !matches!(
                operation.as_str(),
                "hierarchy"
                    | "detach-reporting"
                    | "detach-service"
                    | "detach-position"
                    | "detach-responsibility"
                    | "detach-permission"
                    | "revoke"
                    | "revoke-exclusion"
            )
        {
            return Err(invalid_input("Date is not applicable to this operation"));
        }

        let command = Self {
            options,
            registry: options.registry()?,
            organization: options.organization()?,
        };

        match operation.as_str() {
            "catalog" | "decisions" => command.consult(&operation),
            "hierarchy" => command.hierarchy(),
            "access" => command.access(),
            "install-catalog"
            | "create-service"
            | "create-position"
            | "create-responsibility"
            | "create-permission"
            | "attach-reporting"
            | "detach-reporting"
            | "attach-service"
            | "attach-position"
            | "attach-responsibility"
            | "attach-permission"
            | "detach-service"
            | "detach-position"
            | "detach-responsibility"
            | "detach-permission" => command.structure(&operation),
            "assign-position"
            | "assign-responsibility"
            | "assign-permission"
            | "revoke"
            | "exclude-responsibility"
            | "revoke-exclusion"
            | "suspend"
            | "restore" => command.rights(&operation),
            _ => Err(invalid_input(format!(
                "Unknown graph administration operation: {operation}"
            ))),
        }
    }

    fn consult(&self, operation: &str) -> io::Result<Value> {
        self.registry.graph()?.read(async |transaction| {
            Ok(if operation == "catalog" {
                OrganizationalOperations::new(transaction)
                    .catalog(self.organization)
                    .await?
            } else {
                json!(
                    DecisionOperations::new(transaction)
                        .history(self.organization)
                        .await?
                )
            })
        })
    }

    fn effective_date(&self) -> io::Result<CalendarDate> {
        match self.options.optional("--date") {
            Some(date) => CalendarDate::parse(&date),
            None => Administration::today(),
        }
    }

    fn hierarchy(&self) -> io::Result<Value> {
        let date = self.effective_date()?;

        let collaborator = self
            .options
            .optional("--collaborator")
            .map(|key| self.registry.collaborator_id(&key))
            .transpose()?;
        self.registry.graph()?.read(async |transaction| {
            let hierarchy = HierarchyOperations::new(transaction);
            let mut result = json!({
                "date": date.as_str(),
                "effective": hierarchy.effective(self.organization, &date).await?,
                "history": hierarchy.history(self.organization).await?,
            });
            if let Some(collaborator) = collaborator {
                let context = hierarchy
                    .reporting(self.organization, Some(collaborator), &date)
                    .await?
                    .remove(&collaborator)
                    .unwrap_or_default();
                result["reporting"] = json!(context);
            }
            Ok(result)
        })
    }

    /// Current rights of a collaborator, their sources, and everything that
    /// led to them.
    fn access(&self) -> io::Result<Value> {
        let key = self.options.required("--collaborator")?;
        let collaborator = self.registry.collaborator_id(&key)?;
        let mut result = ToolAdministration::new(&self.registry).describe(
            &key,
            self.organization,
            self.options.page_offset()?,
        )?;

        let (history, suspensions) = self.registry.graph()?.read(async |transaction| {
            Ok((
                AssignmentOperations::new(transaction)
                    .history(self.organization, collaborator)
                    .await?,
                AuthorizationOperations::new(transaction)
                    .suspension_history(self.organization, collaborator)
                    .await?,
            ))
        })?;

        result["history"] = history;
        result["suspensions"] = json!(suspensions);

        Ok(result)
    }

    fn structure(&self, operation: &str) -> io::Result<Value> {
        self.options
            .administration(&self.registry)?
            .execute(async |transaction, act| {
                self.change_structure(operation, transaction, act).await
            })
    }

    async fn change_structure(
        &self,
        operation: &str,
        transaction: &Transaction,
        act: &AdministrativeAct,
    ) -> Result<Value, Box<dyn Error>> {
        let structure = OrganizationalOperations::new(transaction);
        let date = self.effective_date()?;
        let name = || self.options.required("--name");
        let node = |option: &str| self.options.node(option);

        let id = match operation {
            "install-catalog" => {
                json!(OrganizationCatalog::new(transaction, act).install().await?)
            }
            "create-service" => json!(
                structure
                    .create_service(act, &name()?, &self.options.required("--kind")?)
                    .await?
            ),
            "create-position" => json!(
                structure
                    .create_position(act, node("--service-id")?, &name()?)
                    .await?
            ),
            "create-responsibility" => {
                json!(structure.create_responsibility(act, &name()?).await?)
            }
            "create-permission" => json!(structure.create_permission(act, &name()?).await?),
            "attach-reporting" => json!(
                HierarchyOperations::new(transaction)
                    .attach(
                        act,
                        node("--superior-position-id")?,
                        node("--subordinate-position-id")?
                    )
                    .await?
            ),
            "detach-reporting" => {
                HierarchyOperations::new(transaction)
                    .detach_no_retroactive_date(act, self.options.edge("--id")?, &date)
                    .await?;
                return Ok(json!({ "detached": true }));
            }
            "attach-service" => {
                json!(structure.attach_service(act, node("--service-id")?).await?)
            }
            "attach-position" => json!(
                structure
                    .attach_position(act, node("--service-id")?, node("--position-id")?)
                    .await?
            ),
            "attach-responsibility" => json!(
                structure
                    .attach_responsibility(
                        act,
                        node("--position-id")?,
                        node("--responsibility-id")?,
                    )
                    .await?
            ),
            "attach-permission" => json!(
                structure
                    .attach_permission(act, node("--responsibility-id")?, node("--permission-id")?,)
                    .await?
            ),
            _ => {
                match operation {
                    "detach-service" => {
                        structure
                            .detach_service_no_retroactive_date(act, node("--service-id")?, &date)
                            .await?;
                    }
                    "detach-position" => {
                        structure
                            .detach_position_no_retroactive_date(
                                act,
                                node("--service-id")?,
                                node("--position-id")?,
                                &date,
                            )
                            .await?;
                    }
                    "detach-responsibility" => {
                        structure
                            .detach_responsibility_no_retroactive_date(
                                act,
                                node("--position-id")?,
                                node("--responsibility-id")?,
                                &date,
                            )
                            .await?;
                    }
                    _ => {
                        structure
                            .detach_permission_no_retroactive_date(
                                act,
                                node("--responsibility-id")?,
                                node("--permission-id")?,
                                &date,
                            )
                            .await?;
                    }
                }

                return Ok(json!({ "detached": true }));
            }
        };

        Ok(json!({ "id": id }))
    }

    fn rights(&self, operation: &str) -> io::Result<Value> {
        let key = self.options.required("--collaborator")?;
        let collaborator = self.registry.collaborator_id(&key)?;
        let administration = self.options.administration(&self.registry)?;

        let kind = if operation == "assign-position" {
            "assignment"
        } else {
            "permission"
        };

        let id = administration.decide(&key, kind, operation, async |transaction, act| {
            self.change_rights(operation, transaction, act, collaborator)
                .await
        })?;

        Ok(json!({ "id": id, "operation": operation }))
    }

    async fn change_rights(
        &self,
        operation: &str,
        transaction: &Transaction,
        act: &AdministrativeAct,
        collaborator: NodeId,
    ) -> Result<EdgeId, Box<dyn Error>> {
        let assignments = AssignmentOperations::new(transaction);
        let suspensions = SuspensionOperations::new(transaction);
        let today = Administration::today()?;

        match operation {
            "revoke" => {
                let id = self.options.edge("--id")?;
                assignments
                    .revoke_no_retroactive_date(act, collaborator, id, &self.effective_date()?)
                    .await?;
                Ok(id)
            }
            "revoke-exclusion" => {
                let id = self.options.edge("--id")?;
                assignments
                    .revoke_exclusion_no_retroactive_date(
                        act,
                        collaborator,
                        id,
                        &self.effective_date()?,
                    )
                    .await?;
                Ok(id)
            }
            "exclude-responsibility" => {
                assignments
                    .exclude_no_retroactive_date(
                        act,
                        collaborator,
                        self.options.edge("--id")?,
                        self.options.node("--responsibility-id")?,
                        &self.options.period(today.clone())?,
                        &today,
                    )
                    .await
            }
            "suspend" => {
                let permission = self
                    .options
                    .has("--permission-id")
                    .then(|| self.options.node("--permission-id"))
                    .transpose()?;

                suspensions.suspend(act, collaborator, permission).await
            }
            "restore" => {
                let id = self.options.edge("--id")?;
                suspensions.restore(act, collaborator, id).await?;
                Ok(id)
            }
            _ => {
                let (kind, option) = match operation {
                    "assign-position" => (AssignmentKind::Position, "--position-id"),
                    "assign-responsibility" => {
                        (AssignmentKind::Responsibility, "--responsibility-id")
                    }
                    _ => (AssignmentKind::Permission, "--permission-id"),
                };

                assignments
                    .assign_no_retroactive_date(
                        act,
                        kind,
                        collaborator,
                        self.options.node(option)?,
                        &self.options.period(today.clone())?,
                        &today,
                    )
                    .await
            }
        }
    }
}
