use std::{io, path::Path, time::Duration};

use bezotcorp_site_common::{ContentEntry, invalid_data};
use bezotcorp_site_communication::block_on;

use crate::project_paths::studio_core_command;

const LIST_DEADLINE: Duration = Duration::from_secs(2 * 60);
const MAXIMUM_OUTPUT_BYTES: usize = 64 * 1024 * 1024;

pub(crate) fn load_content_entries(project_root: &Path) -> io::Result<Vec<ContentEntry>> {
    let command = studio_core_command(project_root, ["content", "list", "--format", "json"])?;
    let output = block_on(command.capture(b"", LIST_DEADLINE, MAXIMUM_OUTPUT_BYTES))?;

    if !output.is_success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(output.stderr()).to_string(),
        ));
    }

    serde_json::from_slice(output.stdout()).map_err(invalid_data)
}
