use std::io;
use std::path::Path;

use crate::collaborators::identity_store::load_identity;
use crate::collaborators::repositories::ContributionTarget;
use crate::collaborators::session_lock::SessionLock;
use crate::collaborators::sessions::editorial_environment::EditorialEnvironment;
use crate::collaborators::sessions::run_engine::run_engine;
use crate::collaborators::registry::Registry;
use crate::collaborators::sessions::personal_environment::PersonalEnvironment;
use crate::tools::combined_catalog;

pub(crate) fn run_session(
    state_directory: &Path,
    model: &str,
    target: &ContributionTarget,
    team: Option<&Registry>,
    collaborator_key: Option<&str>,
) -> io::Result<()> {
    let state_root = state_directory.canonicalize()?;
    let repository_root = target.repository_root().canonicalize()?;
    let project_root = target.project_root().canonicalize()?;

    if state_root.starts_with(&repository_root)
        || !project_root.starts_with(&repository_root)
    {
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

    let _state_lock = SessionLock::acquire(&state_root)?;
    let _repository_lock = SessionLock::acquire(&git_directory)?;

    let state_directory = state_root.as_path();

    let identity = load_identity(state_directory)?
        .ok_or_else(|| {
            io::Error::other("Collaborator is not initialized")
        })?;

    let mut catalog = combined_catalog()?;

    if team.is_none() {
        let entries = catalog.as_array_mut().ok_or_else(|| {
            io::Error::other("Invalid tool catalog")
        })?;

        entries.retain(|definition| {
            !matches!(
                definition["type"].as_str(),
                Some(
                    "list_collaborators"
                        | "list_messages"
                        | "read_message"
                        | "send_message"
                        | "delegate_task"
                        | "list_tasks"
                        | "read_task"
                        | "update_task"
                        | "reply_message"
                )
            )
        });
    }

    let editorial = EditorialEnvironment::open(
        &identity,
        model,
        state_directory,
        target,
    )?;

    let mut environment = PersonalEnvironment::open(
        editorial,
        state_directory,
        team,
        collaborator_key,
    )?;

    run_engine(
        model,
        identity.persona(),
        state_directory,
        &catalog,
        &mut environment,
    )
}
