use std::{collections::BTreeSet, io, path::Path};

use bezotcorp_common_graph::NodeId;
use serde_json::{Value, json};

use crate::collaborators::sessions::error_summary::ErrorSummary;
use crate::collaborators::{
    AccessSnapshot, AssignmentTransition, EmploymentState, Environment, Registry, SessionBudget,
    ToolRequests,
};
use crate::direct_contact::Client;
use crate::graph::Graph;
use crate::tools::{ToolCatalog, ToolRegistry};

/// Who runs a session, for which organization, and what they may do.
///
/// Permissions only come from the graph and are read again each time they
/// are needed: nothing is kept between two uses, and nothing replaces them
/// when the graph does not answer.
pub(crate) struct SessionAuthority<'a> {
    graph: &'a Graph,
    directory: &'a Path,
    organization: NodeId,
    collaborator: NodeId,
    catalog: Value,
    contact: Option<Client>,
}

impl<'a> SessionAuthority<'a> {
    pub(crate) fn open(
        registry: &'a Registry,
        key: &str,
        directory: &'a Path,
        professional: &Path,
        organization: NodeId,
        catalog: ToolCatalog,
    ) -> io::Result<Self> {
        let graph = registry.graph()?;

        let collaborator = registry.collaborator_id(key)?;
        AssignmentTransition::recover(graph, professional, organization, collaborator)?;

        Ok(Self {
            graph,
            directory,
            organization,
            collaborator,
            catalog: catalog.into_value(),
            contact: Client::optional(registry.root(), collaborator),
        })
    }

    /// Current rights and the tools of this session they open. An empty
    /// registry is a verified inactive session, not a graph failure.
    pub(crate) fn current(&self) -> io::Result<(AccessSnapshot, EmploymentState, ToolRegistry)> {
        let (access, employment, tools) = self.resolve()?;

        if let Err(error) = self.reconcile_requests(&access) {
            eprintln!("Tool request reconciliation postponed: {error}");
        }

        Ok((access, employment, tools))
    }

    pub(crate) fn stamp(
        access: &AccessSnapshot,
        employment: &EmploymentState,
        tools: &ToolRegistry,
    ) -> Value {
        json!([
            access.context(),
            access.professional(),
            employment.professional_context(),
            tools.names()
        ])
    }

    /// Runs an action if it is authorized now. Rights may have changed since
    /// the action was chosen.
    ///
    /// The result, refusals included, is meant for the collaborator. An
    /// error means that the rights could not be verified: nothing was run.
    pub(crate) fn perform(
        &self,
        environment: &mut impl Environment,
        action: Value,
        expected: &Value,
        budget: &SessionBudget,
    ) -> io::Result<Option<Value>> {
        let (access, employment, tools) = self.resolve()?;
        if &Self::stamp(&access, &employment, &tools) != expected {
            return Ok(None);
        }
        let scope = tools.names();
        let checkpoint = || self.checkpoint(expected, budget);

        let result = tools.authorize(&action).map(str::to_string).map(|name| {
            let result = checkpoint().and_then(|()| {
                if Client::is_action(&name) {
                    self.contact
                        .as_ref()
                        .ok_or_else(|| io::Error::other("Private contact unavailable"))?
                        .execute(&name, &action)
                } else {
                    environment.execute(action, &access, &scope, &checkpoint)
                }
            });
            (result, name)
        });

        Ok(Some(match result {
            Ok((Ok(value), name)) if Client::is_action(&name) => json!({
                "action": name, "success": true, "result": value,
            }),
            Ok((Err(error), name)) if Client::is_action(&name) => json!({
                "action": name, "success": false,
                "error": ErrorSummary::new(&error.to_string()).into_string(),
            }),
            Ok((Ok(value), name)) => json!({
                "action": name,
                "organization_id": access.organization_id(),
                "success": true,
                "result": value,
            }),
            Ok((Err(error), name)) => json!({
                "action": name,
                "organization_id": access.organization_id(),
                "success": false,
                "error": ErrorSummary::new(&error.to_string()).into_string(),
            }),
            Err(error) => json!({
                "success": false,
                "error": ErrorSummary::new(&error.to_string()).into_string(),
            }),
        }))
    }

    pub(crate) fn checkpoint(&self, expected: &Value, budget: &SessionBudget) -> io::Result<()> {
        if budget.is_exhausted() {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "Session budget exhausted",
            ));
        }

        let (access, employment, tools) = self.resolve()?;
        if &Self::stamp(&access, &employment, &tools) != expected {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Session authority changed",
            ));
        }

        Ok(())
    }

    /// Closes the requests satisfied by any decision, including one whose
    /// announcement was interrupted or that takes effect later. An
    /// administrative operation in progress does it itself.
    fn reconcile_requests(&self, access: &AccessSnapshot) -> io::Result<()> {
        match ToolRequests::reconcile(self.directory, self.organization, &access.effective()) {
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(()),
            result => result,
        }
    }

    fn resolve(&self) -> io::Result<(AccessSnapshot, EmploymentState, ToolRegistry)> {
        let access = AccessSnapshot::load(self.graph, self.organization, self.collaborator)?;
        let employment = EmploymentState::load(self.directory)?;

        // During work refusal retain communication permissions; individual
        // self-management is available independently of assigned permissions.
        let retained = if employment.is_working() {
            None
        } else {
            Some(
                ToolCatalog::merge([ToolCatalog::personal(), ToolCatalog::communication()])
                    .permission_names(),
            )
        };

        let mut granted = access
            .effective()
            .into_iter()
            .filter(|name| {
                retained
                    .as_ref()
                    .is_none_or(|retained| retained.contains(name))
            })
            .filter(|name| self.offers(name) && !ToolCatalog::is_intrinsic(name))
            .collect::<BTreeSet<_>>();

        // A verified organizational relationship allows the collaborator
        // to manage their own situation even if all job rights are suspended.
        if access.is_member() {
            granted.extend(ToolCatalog::personal().names().into_iter().filter(|name| {
                ToolCatalog::is_intrinsic(name) && !Client::is_action(name) && self.offers(name)
            }));
        }

        if self.contact.is_some() {
            granted.extend(
                ToolCatalog::direct_contact()
                    .names()
                    .into_iter()
                    .filter(|name| self.offers(name)),
            );
        }
        let tools = ToolRegistry::new(
            self.catalog.clone(),
            &granted.into_iter().collect::<Vec<_>>(),
        )?;

        Ok((access, employment, tools))
    }

    fn offers(&self, name: &str) -> bool {
        self.catalog
            .as_array()
            .into_iter()
            .flatten()
            .any(|definition| definition["type"] == name)
    }
}
