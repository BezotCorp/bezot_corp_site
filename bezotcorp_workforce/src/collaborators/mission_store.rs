use std::io;
use std::path::Path;

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::mission::Mission;

pub(crate) fn load_mission(
    directory: &Path,
) -> io::Result<Option<Mission>> {
    let directory = Directory::open(directory)?;
    let path = RelativePath::new("mission.json")?;

    if directory.entry_kind(&path)?.is_none() {
        return Ok(None);
    }

    let content = File::read(&directory, &path)?;

    serde_json::from_slice(&content)
        .map(Some)
        .map_err(invalid_data)
}

pub(crate) fn save_mission(
    directory: &Path,
    mission: &Mission,
) -> io::Result<()> {
    let directory = Directory::open(directory)?;
    let path = RelativePath::new("mission.json")?;
    let content =
        serde_json::to_vec_pretty(mission).map_err(invalid_data)?;

    File::replace(&directory, &path, &content).map_err(io::Error::from)
}
