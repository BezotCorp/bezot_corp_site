use std::io;

use bezotcorp_common_graph::{AssignmentKind, AssignmentOperations, NodeId, ValidityPeriod};
use serde_json::{Value, json};

use crate::administration::Administration;
use crate::collaborators::{AccessSnapshot, OrganizationCatalog, Registry, ToolRequests};
use crate::tools::ToolCatalog;

/// Tools given one by one to a collaborator, and the requests they made.
pub(crate) struct ToolAdministration<'a> {
    team: &'a Registry,
}

impl<'a> ToolAdministration<'a> {
    pub(crate) fn new(team: &'a Registry) -> Self {
        Self { team }
    }

    pub(crate) fn describe(
        &self,
        key: &str,
        organization: NodeId,
        offset: usize,
    ) -> io::Result<Value> {
        let access = self.access(key, organization)?;
        let directory = self.team.directory(key)?;

        let requests = if directory.is_dir() {
            ToolRequests::load(&directory)?.page(&directory, organization, offset)?
        } else {
            json!({"count": 0, "offset": offset, "next_offset": null, "entries": []})
        };

        Ok(json!({
            "collaborator": key,
            "organization_id": organization,
            "professional": access.professional(),
            "permissions": access.context(),
            "sources": access.justifications(),
            "requests": requests,
        }))
    }

    pub(crate) fn grant(
        &self,
        administration: &Administration<'_>,
        key: &str,
        name: &str,
    ) -> io::Result<Value> {
        let name = name.trim();
        let organization = administration.organization();
        let collaborator = self.team.collaborator_id(key)?;

        ToolCatalog::combined().require_permission(name)?;

        let granted = administration.decide(
            key,
            "permission",
            &format!("grant:{name}"),
            async |transaction, act| {
                let held =
                    AccessSnapshot::load_all(transaction, Some(organization), Some(collaborator))
                        .await?
                        .into_values()
                        .flatten()
                        .any(|access| {
                            access
                                .justifications()
                                .iter()
                                .any(|source| source.permission() == name)
                        });

                if held {
                    return Ok(false);
                }

                let today = Administration::today()?;
                let permission = OrganizationCatalog::new(transaction, act)
                    .permission(name)
                    .await?;

                AssignmentOperations::new(transaction)
                    .assign_no_retroactive_date(
                        act,
                        AssignmentKind::Permission,
                        collaborator,
                        permission,
                        &ValidityPeriod::new(today.clone(), None)?,
                        &today,
                    )
                    .await?;

                Ok(true)
            },
        )?;

        // A suspension outlives any grant.
        let usable = self
            .access(key, organization)?
            .effective()
            .iter()
            .any(|tool| tool == name);

        Ok(json!({
            "collaborator": key,
            "tool": name,
            "status": if granted { "granted_individually" } else { "already_available" },
            "suspended": !usable,
        }))
    }

    /// Withdraws the individual grants of a tool. What a position or a
    /// responsibility requires cannot be withdrawn this way.
    pub(crate) fn revoke(
        &self,
        administration: &Administration<'_>,
        key: &str,
        name: &str,
    ) -> io::Result<Value> {
        let name = name.trim();
        let organization = administration.organization();
        let collaborator = self.team.collaborator_id(key)?;

        let (revoked, required) = administration.decide(
            key,
            "permission",
            &format!("revoke:{name}"),
            async |transaction, act| {
                let sources =
                    AccessSnapshot::load_all(transaction, Some(organization), Some(collaborator))
                        .await?
                        .into_values()
                        .flatten()
                        .flat_map(|access| access.justifications().to_vec())
                        .filter(|source| source.permission() == name)
                        .collect::<Vec<_>>();

                let (individual, required): (Vec<_>, Vec<_>) = sources
                    .into_iter()
                    .partition(|source| source.source() == AssignmentKind::Permission);

                if individual.is_empty() && !required.is_empty() {
                    return Err(io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        "Tool permission is required by the collaborator responsibilities",
                    )
                    .into());
                }

                for source in &individual {
                    AssignmentOperations::new(transaction)
                        .revoke_no_retroactive_date(
                            act,
                            collaborator,
                            source.assignment_id(),
                            &Administration::today()?,
                        )
                        .await?;
                }

                Ok((!individual.is_empty(), !required.is_empty()))
            },
        )?;

        Ok(json!({
            "collaborator": key,
            "tool": name,
            "status": if revoked { "revoked" } else { "not_individually_granted" },
            "still_required_by_responsibilities": required,
        }))
    }

    pub(crate) fn decline(
        &self,
        administration: &Administration<'_>,
        key: &str,
        name: &str,
    ) -> io::Result<Value> {
        let name = name.trim();

        administration.announce(key, "permission", &format!("decline:{name}"), || {
            administration.authorize()?;

            ToolRequests::decline(
                &self.team.directory(key)?,
                administration.organization(),
                name,
            )
        })?;

        Ok(json!({
            "collaborator": key,
            "tool": name,
            "status": "declined",
        }))
    }

    fn access(&self, key: &str, organization: NodeId) -> io::Result<AccessSnapshot> {
        AccessSnapshot::load(
            self.team.graph()?,
            organization,
            self.team.collaborator_id(key)?,
        )
    }
}
