use std::fs;
use std::io;
use std::path::Path;

use bezotcorp_site_common::{PostEditorState, new_uuid, today_yyyy_mm_dd};

use crate::collaborators::contribution_message::ContributionMessage;
use crate::collaborators::experience::Experience;
use crate::collaborators::experience_store::record_experience;
use crate::collaborators::identity_store::load_identity;
use crate::collaborators::mission::Mission;
use crate::collaborators::mission_store::{
    load_mission, save_mission,
};
use crate::collaborators::repositories::{ContributionTarget, Repository};
use crate::tools::save_post_via_core;

pub(crate) fn run_mission(
    target: &ContributionTarget,
    state_directory: &Path,
    model: &str,
    selected_article: &PostEditorState,
) -> io::Result<String> {
    let project_root = target.project_root().canonicalize()?;
    let repository_root = target.repository_root().canonicalize()?;
    let state_directory = state_directory.canonicalize()?;

    if !project_root.starts_with(&repository_root)
        || state_directory.starts_with(&repository_root)
    {
        return Err(io::Error::other(
            "Invalid collaborator project or state directory",
        ));
    }

    let identity = load_identity(&state_directory)?
        .ok_or_else(|| {
            io::Error::other("Collaborator is not initialized")
        })?;

    let repository = Repository::open(
        &repository_root,
        target.upstream(),
        target.fork(),
        target.account(),
        target.forge(),
    )?;

    let today = today_yyyy_mm_dd();

    let mut mission = match load_mission(&state_directory)? {
        Some(mission)
            if mission.article().id == selected_article.id =>
        {
            if let Some(url) = mission.pull_request() {
                return Ok(url.to_string());
            }

            mission
        }
        Some(mission) if mission.pull_request().is_none() => {
            return Err(io::Error::other(
                "Another editorial contribution is awaiting completion",
            ));
        }
        Some(mission) if mission.date() == today => {
            return Err(io::Error::other(
                "Daily editorial contribution quota already reached",
            ));
        }
        _ => {
            if repository.has_open_pull_request()? {
                return Err(io::Error::other(
                    "An editorial pull request is pending",
                ));
            }

            repository.require_clean()?;
            repository.synchronize()?;

            let conventions_path =
                repository_root.join("CONTRIBUTING.md");

            let conventions = match fs::read_to_string(
                conventions_path,
            ) {
                Ok(content) => content,
                Err(error)
                    if error.kind() == io::ErrorKind::NotFound =>
                {
                    String::new()
                }
                Err(error) => return Err(error),
            };

            let template = fs::read_to_string(
                repository_root.join(
                    ".github/PULL_REQUEST_TEMPLATE/editorial.md",
                ),
            )?;

            let mut article = selected_article.clone();

            article.author = identity.full_name();
            article.date = today.clone();
            article.status = "published".to_string();

            let message = ContributionMessage::generate(
                model,
                identity.persona(),
                &conventions,
                &template,
                &article,
            )?;

            let (title, body, pull_request_body) =
                message.into_parts();

            let mut mission = Mission::new(
                today,
                format!("content/editorial-{}", new_uuid()),
                article,
                title,
                body,
                pull_request_body,
            );

            mission.record_base_commit(repository.head()?);

            save_mission(&state_directory, &mission)?;

            mission
        }
    };

    let base = mission.base_commit()
        .ok_or_else(|| {
            io::Error::other(
                "Editorial mission has no recorded base commit",
            )
        })?
        .to_string();

    repository.ensure_branch(mission.branch(), &base)?;

    let content_root = project_root.join("content");

    if mission.prepared_tree().is_none() {
        if mission.commit().is_some() {
            return Err(io::Error::other(
                "Editorial mission has no prepared tree",
            ));
        }

        repository.require_commit(&base)?;

        save_post_via_core(
            &project_root,
            mission.article(),
        )?;

        let tree = repository.prepare_content(
            mission.branch(),
            &content_root,
            &mission.article().date,
            &mission.article().id,
        )?;

        mission.record_prepared_tree(tree);

        save_mission(&state_directory, &mission)?;
    }

    let tree = mission.prepared_tree()
        .ok_or_else(|| {
            io::Error::other("Missing prepared editorial tree")
        })?
        .to_string();

    let current = repository.head()?;

    let commit = match mission.commit() {
        Some(recorded) => recorded.to_string(),

        None if current == base => {
            repository.commit_prepared(
                mission.branch(),
                &base,
                &tree,
                mission.commit_title(),
                mission.commit_body(),
            )?
        }

        None => current,
    };

    repository.verify_contribution(
        mission.branch(),
        &base,
        &tree,
        &commit,
        mission.commit_title(),
        &content_root,
    )?;

    if mission.commit().is_none() {
        mission.record_commit(commit);

        save_mission(&state_directory, &mission)?;
    }

    let url = match repository.find_pull_request(
        mission.branch(),
    )? {
        Some(url) => url,
        None => {
            repository.push(mission.branch())?;

            repository.create_pull_request(
                mission.branch(),
                mission.commit_title(),
                mission.pull_request_body(),
            )?
        }
    };

    mission.record_pull_request(url.clone());
    save_mission(&state_directory, &mission)?;

    record_experience(
        &state_directory,
        Experience::ContributionSubmitted {
            date: mission.date().to_string(),
            article_id: mission.article().id.clone(),
            title: mission.article().fr.title.clone(),
            pull_request: url.clone(),
        },
    )?;

    Ok(url)
}
