use std::{io, path::Path};

use bezotcorp_common_graph::NodeId;
use serde_json::{Value, json};

use crate::collaborators::sessions::error_summary::ErrorSummary;
use crate::collaborators::{
    AccessSnapshot, AssignmentTransition, EmploymentState, Environment, Registry, ToolRequests,
};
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

        AssignmentTransition::recover(graph, professional)?;

        Ok(Self {
            graph,
            directory,
            organization,
            collaborator: registry.collaborator_id(key)?,
            catalog: catalog.into_value(),
        })
    }

    /// Current rights and the tools of this session they open. Fails when
    /// they cannot be verified or when they open none.
    pub(crate) fn current(&self) -> io::Result<(AccessSnapshot, EmploymentState, ToolRegistry)> {
        let (access, employment, tools) = self.resolve()?;

        self.reconcile_requests(&access)?;

        if tools.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "The collaborator has no usable tool in this organization",
            ));
        }

        Ok((access, employment, tools))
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
    ) -> io::Result<Value> {
        let (access, _, tools) = self.resolve()?;

        let result = tools
            .authorize(&action)
            .map(str::to_string)
            .map(|name| (environment.execute(action, &access), name));

        Ok(match result {
            Ok((Ok(value), name)) => json!({
                "action": name,
                "success": true,
                "result": value,
            }),
            Ok((Err(error), name)) => json!({
                "action": name,
                "success": false,
                "error": ErrorSummary::new(&error.to_string()).into_string(),
            }),
            Err(error) => json!({
                "success": false,
                "error": ErrorSummary::new(&error.to_string()).into_string(),
            }),
        })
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

        // A collaborator who has chosen not to work keeps, among their own
        // permissions, those needed to discuss the situation or resume work.
        let retained = if employment.is_working() {
            None
        } else {
            Some(
                ToolCatalog::merge([ToolCatalog::personal(), ToolCatalog::communication()])
                    .permission_names(),
            )
        };

        let granted = access
            .effective()
            .into_iter()
            .filter(|name| {
                retained
                    .as_ref()
                    .is_none_or(|retained| retained.contains(name))
            })
            .filter(|name| self.offers(name))
            .collect::<Vec<_>>();

        let tools = ToolRegistry::new(self.catalog.clone(), &granted)?;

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
