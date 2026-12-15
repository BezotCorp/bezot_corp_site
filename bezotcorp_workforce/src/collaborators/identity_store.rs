use std::io;
use std::path::Path;

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::identity::Identity;

pub(crate) fn load_identity(
    directory: &Path,
) -> io::Result<Option<Identity>> {
    let directory = Directory::open(directory)?;
    let path = RelativePath::new("identity.json")?;

    if directory.entry_kind(&path)?.is_none() {
        return Ok(None);
    }

    let content = File::read(&directory, &path)?;
    let identity: Identity =
        serde_json::from_slice(&content).map_err(invalid_data)?;

    identity.validate()?;

    Ok(Some(identity))
}

pub(crate) fn save_identity(
    directory: &Path,
    identity: &Identity,
) -> io::Result<()> {
    identity.validate()?;

    let directory = Directory::open(directory)?;
    let path = RelativePath::new("identity.json")?;
    let content =
        serde_json::to_vec_pretty(identity).map_err(invalid_data)?;

    File::replace(&directory, &path, &content).map_err(io::Error::from)
}
