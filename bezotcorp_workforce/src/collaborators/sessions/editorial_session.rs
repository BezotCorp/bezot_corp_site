use std::io;
use std::path::Path;

use bezotcorp_common_graph::NodeId;

use crate::collaborators::{
    ContributionTarget, DirectoryLock, EditorialEnvironment, Engine, Identity, IndividualSession,
    Persona, PersonalEnvironment, Registry, RepositoryOwnership, SessionAuthority,
};
use crate::direct_contact::Client;
use crate::editorial_target_configuration::EditorialTargetConfiguration;
use crate::tools::ToolCatalog;

pub(crate) struct EditorialSession<'a> {
    state_directory: &'a Path,
    model: &'a str,
    target: &'a EditorialTargetConfiguration,
    team: &'a Registry,
    collaborator_key: &'a str,
    organization: NodeId,
}

impl<'a> EditorialSession<'a> {
    pub(crate) fn new(
        state_directory: &'a Path,
        model: &'a str,
        target: &'a EditorialTargetConfiguration,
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
        let state_lock = DirectoryLock::session(&state_root)?;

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
        let (access, employment, tools) = authority.current()?;
        if !access.is_member() || tools.is_empty() {
            return self.run_individual(state_directory);
        }
        if !employment.is_working()
            || !tools
                .names()
                .iter()
                .any(|name| ToolCatalog::editorial().permission_names().contains(name))
        {
            return self.run_personal(state_directory, &professional, &persona, None);
        }

        // A missing clone or forge configuration must not suppress the
        // collaborator's independent personal and communication tools.
        let (target, repository_lock) = match self.prepare_target(state_directory, &professional) {
            Ok(prepared) => prepared,
            Err(error) => {
                eprintln!("Editorial target unavailable: {error}");
                return self.run_personal(state_directory, &professional, &persona, Some(error));
            }
        };

        let editorial = match EditorialEnvironment::open(
            &identity,
            &persona,
            self.model,
            state_directory,
            &professional,
            &target,
        ) {
            Ok(editorial) => editorial,
            Err(error) => {
                eprintln!("Editorial workspace unavailable: {error}");
                drop(repository_lock);
                return self.run_personal(state_directory, &professional, &persona, Some(error));
            }
        };

        let mut environment = PersonalEnvironment::open(
            editorial,
            state_directory,
            &professional,
            self.team,
            self.collaborator_key,
        )?;

        let result = Engine::new(
            self.model,
            &persona,
            state_directory,
            &professional,
            &authority,
        )
        .run(&mut environment);

        drop(repository_lock);
        drop(state_lock);
        result
    }

    fn run_personal(
        &self,
        directory: &Path,
        professional: &Path,
        persona: &str,
        fallback_error: Option<io::Error>,
    ) -> io::Result<()> {
        let authority = SessionAuthority::open(
            self.team,
            self.collaborator_key,
            directory,
            professional,
            self.organization,
            ToolCatalog::merge([
                ToolCatalog::personal(),
                ToolCatalog::communication(),
                ToolCatalog::web(),
            ]),
        )?;
        let (access, _, tools) = authority.current()?;
        if !access.is_member() || tools.is_empty() {
            self.run_individual(directory)?;
            return fallback_error.map_or(Ok(()), Err);
        }
        let mut environment = PersonalEnvironment::open(
            crate::collaborators::sessions::empty_environment::EmptyEnvironment,
            directory,
            professional,
            self.team,
            self.collaborator_key,
        )?;
        Engine::new(self.model, persona, directory, professional, &authority).run(&mut environment)
    }

    fn run_individual(&self, directory: &Path) -> io::Result<()> {
        let client = Client::optional(
            self.team.root(),
            self.team.collaborator_id(self.collaborator_key)?,
        );
        IndividualSession::run_locked(directory, self.model, client.as_ref(), false)
    }

    fn prepare_target(
        &self,
        state_root: &Path,
        professional: &Path,
    ) -> io::Result<(ContributionTarget, DirectoryLock)> {
        let target = self.target.resolve(professional)?;
        let repository_root = target.repository_root().canonicalize()?;
        let project_root = target.project_root().canonicalize()?;

        if state_root.starts_with(&repository_root) || !project_root.starts_with(&repository_root) {
            return Err(io::Error::other(
                "Invalid collaborator project or state directory",
            ));
        }

        let git_directory = repository_root.join(".git");
        if !git_directory.symlink_metadata()?.file_type().is_dir() {
            return Err(io::Error::other(
                "A standalone collaborator Git clone is required",
            ));
        }
        let repository_lock = DirectoryLock::session(&git_directory)?;
        RepositoryOwnership::claim(
            &git_directory,
            self.organization,
            self.team.collaborator_id(self.collaborator_key)?,
        )?;

        Ok((target, repository_lock))
    }
}
