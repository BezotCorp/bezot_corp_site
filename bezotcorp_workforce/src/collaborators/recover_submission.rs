use std::io;
use std::path::Path;

use crate::collaborators::experience::Experience;
use crate::collaborators::experience_store::record_experience;
use crate::collaborators::mission_store::load_mission;
use crate::collaborators::workspaces::Workspace;

pub(crate) fn recover_submission(
    directory: &Path,
    workspace: &mut Workspace,
) -> io::Result<()> {
    let Some(mission) = load_mission(directory)? else {
        return Ok(());
    };

    let Some(url) = mission.pull_request() else {
        return Ok(());
    };

    if mission.commit().is_none() {
        return Err(io::Error::other(
            "Submitted editorial mission has no commit",
        ));
    }

    let article = mission.article();
    let draft = workspace.draft(&article.id)?;

    let requires_save = match draft.submitted_pull_request() {
        Some(previous) if previous == url => false,

        Some(_) => {
            return Err(io::Error::other(
                "Mission and draft reference different pull requests",
            ));
        }

        None => {
            workspace.record_submission(
                &article.id,
                url.to_string(),
            )?;

            true
        }
    };

    record_experience(
        directory,
        Experience::ContributionSubmitted {
            date: mission.date().to_string(),
            article_id: article.id.clone(),
            title: article.fr.title.clone(),
            pull_request: url.to_string(),
        },
    )?;

    if requires_save {
        workspace.save(directory)?;
    }

    Ok(())
}
