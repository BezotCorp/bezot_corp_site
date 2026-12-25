use std::io;
use std::path::Path;

use bezotcorp_common_graph::NodeId;

use crate::collaborators::{
    ContributionTarget, DirectoryLock, EditorialEnvironment, Engine, Identity,
    Persona, PersonalEnvironment, Registry, RepositoryOwnership, SessionAuthority,
};
use crate::tools::ToolCatalog;

pub(crate) struct EditorialSession<'a> {
    state_directory: &'a Path,
    model: &'a str,
    target: &'a ContributionTarget,
    team: &'a Registry,
    collaborator_key: &'a str,
    organization: NodeId,
}

impl<'a> EditorialSession<'a> {
    pub(crate) fn new(
        state_directory: &'a Path,
        model: &'a str,
        target: &'a ContributionTarget,
        team: &'a Registry,
        collaborator_key: &'a str,
        organization: NodeId,
    ) -> Self {
        Self {
            state_directory,
            model,
            target,
            team,
            collaborator_key,
            organization,
        }
    }

    pub(crate) fn run(&self) -> io::Result<()> {
        let state_root = self.state_directory.canonicalize()?;
        let repository_root = self.target.repository_root().canonicalize()?;
        let project_root = self.target.project_root().canonicalize()?;

        if state_root.starts_with(&repository_root) || !project_root.starts_with(&repository_root) {
            return Err(io::Error::other(
                "Invalid collaborator project or state directory",
            ));
        }

        let git_directory = repository_root.join(".git");

        if !git_directory.is_dir() {
            return Err(io::Error::other(
                "A standalone collaborator Git clone is required",
            ));
        }

        let _state_lock = DirectoryLock::session(&state_root)?;
        let _repository_lock = DirectoryLock::session(&git_directory)?;

        let state_directory = state_root.as_path();
        let professional = self
            .team
            .professional_directory(self.collaborator_key, self.organization)?;

        let identity = Identity::load(state_directory)?
            .ok_or_else(|| io::Error::other("Collaborator is not initialized"))?;

        let persona = Persona::load(state_directory)?
            .ok_or_else(|| io::Error::other("Collaborator persona is missing"))?;

        let persona = persona.prompt()?;

        let authority = SessionAuthority::open(
            self.team,
            self.collaborator_key,
            state_directory,
            &professional,
            self.organization,
            ToolCatalog::combined(),
        )?;

        // Nothing touches the clone before the rights are verified.
        authority.current()?;
        RepositoryOwnership::claim(&git_directory, self.organization)?;

        let editorial = EditorialEnvironment::open(
            &identity,
            &persona,
            self.model,
            state_directory,
            &professional,
            self.target,
        )?;

        let mut environment = PersonalEnvironment::open(
            editorial,
            state_directory,
            &professional,
            self.team,
            self.collaborator_key,
        )?;

        Engine::new(
            self.model,
            &persona,
            state_directory,
            &professional,
            &authority,
        )
        .run(&mut environment)
    }
}
