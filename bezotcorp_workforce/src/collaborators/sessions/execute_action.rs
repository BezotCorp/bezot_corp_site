use std::io;
use std::path::Path;

use serde_json::{Value, json};

use bezotcorp_site_common::today_yyyy_mm_dd;

use crate::collaborators::decisions::Action;
use crate::collaborators::identity::Identity;
use crate::collaborators::repositories::ContributionTarget;
use crate::collaborators::run_mission::run_mission;
use crate::collaborators::workspaces::Workspace;
use crate::tools::generate_editorial;

pub(crate) fn execute_action(
    action: Action,
    workspace: &mut Workspace,
    identity: &Identity,
    model: &str,
    state_directory: &Path,
    target: &ContributionTarget,
) -> io::Result<Value> {
    match action {
        Action::ListDrafts => workspace.inventory(),

        Action::ReadDraft { id } => {
            let draft = workspace.draft(&id)?;

            serde_json::to_value(draft)
                .map_err(io::Error::other)
        }

        Action::CreateDraft { instructions } => {
            validate_instructions(&instructions)?;

            let article = generate_editorial(
                target.project_root(),
                model,
                &identity.full_name(),
                Some(identity.persona()),
                Some(&instructions),
            )?;

            let id = workspace.create_draft(article)?;

            Ok(json!({
                "draft_id": id,
                "status": "created",
            }))
        }

        Action::ReviseDraft { id, instructions } => {
            validate_instructions(&instructions)?;

            let draft = workspace.draft(&id)?;

            if !draft.is_editable() {
                return Err(io::Error::other(
                    "Draft is no longer editable",
                ));
            }

            let previous =
                serde_json::to_string(draft.article())
                    .map_err(io::Error::other)?;

            let context = format!(
                "Révise ton article existant selon tes instructions.\n\
                 Instructions : {instructions}\n\
                 Article existant : {previous}"
            );

            let article = generate_editorial(
                target.project_root(),
                model,
                &identity.full_name(),
                Some(identity.persona()),
                Some(&context),
            )?;

            workspace.revise_draft(&id, article)?;

            Ok(json!({
                "draft_id": id,
                "status": "revised",
            }))
        }

        Action::ScheduleDraft { id, date } => {
            validate_date(&date)?;
            workspace.schedule_draft(&id, date.clone())?;

            Ok(json!({
                "draft_id": id,
                "scheduled_date": date,
            }))
        }

        Action::UnscheduleDraft { id } => {
            workspace.unschedule_draft(&id)?;

            Ok(json!({
                "draft_id": id,
                "status": "unscheduled",
            }))
        }

        Action::AbandonDraft { id } => {
            workspace.abandon_draft(&id)?;

            Ok(json!({
                "draft_id": id,
                "status": "abandoned",
            }))
        }

        Action::SubmitDraft { id } => {
            let draft = workspace.draft(&id)?;

            draft.require_submittable(
                &today_yyyy_mm_dd(),
            )?;

            let url = run_mission(
                target,
                state_directory,
                model,
                draft.article(),
            )?;

            workspace.record_submission(
                &id,
                url.clone(),
            )?;

            Ok(json!({
                "draft_id": id,
                "status": "submitted",
                "pull_request": url,
            }))
        }

        _ => Err(io::Error::other(
            "Action is not authorized in this session",
        )),
    }
}

fn validate_instructions(instructions: &str) -> io::Result<()> {
    if instructions.trim().is_empty()
        || instructions.len() > 32 * 1024
    {
        return Err(io::Error::other(
            "Invalid editorial instructions",
        ));
    }

    Ok(())
}

fn validate_date(date: &str) -> io::Result<()> {
    let invalid = || io::Error::other(
        "Invalid calendar date; expected YYYY-MM-DD",
    );

    let bytes = date.as_bytes();

    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes.iter().enumerate().any(|(index, byte)| {
            index != 4
                && index != 7
                && !byte.is_ascii_digit()
        })
    {
        return Err(invalid());
    }

    let year: u32 = date[0..4]
        .parse()
        .map_err(|_| invalid())?;

    let month: u32 = date[5..7]
        .parse()
        .map_err(|_| invalid())?;

    let day: u32 = date[8..10]
        .parse()
        .map_err(|_| invalid())?;

    let leap = year.is_multiple_of(4)
        && (!year.is_multiple_of(100)
            || year.is_multiple_of(400));

    let maximum_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return Err(invalid()),
    };

    if year == 0 || day == 0 || day > maximum_day {
        return Err(invalid());
    }

    Ok(())
}
