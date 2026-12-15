use std::io;
use std::path::Path;

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::experience::Experience;

pub(crate) fn record_experience(
    directory: &Path,
    experience: Experience,
) -> io::Result<()> {
    let directory = Directory::open(directory)?;
    let path = RelativePath::new("experiences.json")?;

    let mut experiences: Vec<Experience> =
        if directory.entry_kind(&path)?.is_some() {
            let content = File::read(&directory, &path)?;
            serde_json::from_slice(&content).map_err(invalid_data)?
        } else {
            Vec::new()
        };

    if let Experience::ContributionSubmitted {
        article_id,
        pull_request,
        ..
    } = &experience
    {
        for previous in &experiences {
            if let Experience::ContributionSubmitted {
                article_id: previous_article,
                pull_request: previous_request,
                ..
            } = previous
            {
                if previous_article == article_id
                    && previous_request == pull_request
                {
                    return Ok(());
                }

                if previous_article == article_id
                    || previous_request == pull_request
                {
                    return Err(io::Error::other(
                        "Conflicting editorial submission experience",
                    ));
                }
            }
        }
    }

    if matches!(&experience, Experience::Initialized { .. })
        && experiences.iter().any(|previous| {
            matches!(previous, Experience::Initialized { .. })
        })
    {
        return Ok(());
    }

    experiences.push(experience);

    let content =
        serde_json::to_vec_pretty(&experiences).map_err(invalid_data)?;

    File::replace(&directory, &path, &content).map_err(io::Error::from)
}
