use std::io;
use std::path::Path;

use crate::collaborators::{
    ContributionTarget, DirectoryLock, EditorialEnvironment, Engine, Identity,
    Persona, PersonalEnvironment, Registry,
};
use crate::tools::ToolCatalog;

pub(crate) struct EditorialSession<'a> {
    state_directory: &'a Path,
    model: &'a str,
    target: &'a ContributionTarget,
    team: Option<&'a Registry>,
    collaborator_key: Option<&'a str>,
}

impl<'a> EditorialSession<'a> {
    pub(crate) fn new(
        state_directory: &'a Path,
        model: &'a str,
        target: &'a ContributionTarget,
        team: Option<&'a Registry>,
        collaborator_key: Option<&'a str>,
    ) -> Self {
        Self {
            state_directory,
            model,
            target,
            team,
            collaborator_key,
        }
    }

    pub(crate) fn run(&self) -> io::Result<()> {
        if let (Some(team), Some(key)) =
            (self.team, self.collaborator_key)
        {
            let collaborator = team.show(key)?;

            if collaborator["kind"] != "artificial_intelligence" {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Autonomous sessions require an artificial collaborator",
                ));
            }
        }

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

        let identity = Identity::load(state_directory)?
            .ok_or_else(|| io::Error::other("Collaborator is not initialized"))?;

        let persona = Persona::load(state_directory)?
            .ok_or_else(|| io::Error::other("Collaborator persona is missing"))?;

        let persona = persona.prompt()?;

        let mut catalog = ToolCatalog::combined();

        if self.team.is_none() {
            catalog = catalog.without(&ToolCatalog::communication());
        }

        let catalog = catalog.into_value();

        let editorial = EditorialEnvironment::open(
            &identity,
            &persona,
            self.model,
            state_directory,
            self.target,
        )?;

        let mut environment = PersonalEnvironment::open(
            editorial,
            state_directory,
            self.team,
            self.collaborator_key,
        )?;

        Engine::new(
            self.model,
            &persona,
            state_directory,
            &catalog,
        )
        .run(&mut environment)
    }
}
