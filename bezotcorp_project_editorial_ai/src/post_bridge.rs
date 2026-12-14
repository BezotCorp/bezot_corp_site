use std::{io, path::Path, time::Duration};

use bezotcorp_site_common::{PostEditorState, invalid_data};
use bezotcorp_site_communication::block_on;

use crate::project_paths::studio_core_command;

const GET_DEADLINE: Duration = Duration::from_secs(2 * 60);
/// Saving a published post pushes a branch and opens and merges a pull
/// request.
const SAVE_DEADLINE: Duration = Duration::from_secs(15 * 60);
const MAXIMUM_OUTPUT_BYTES: usize = 64 * 1024 * 1024;

/// Loads a post's full editable content by shelling out to
/// `bezotcorp_project_studio_core`, the same path the studio UI uses. Editorial
/// automation must never read post JSON files directly.
pub(crate) fn load_post_via_core(
    project_root: &Path,
    post_id: &str,
) -> io::Result<PostEditorState> {
    let command = studio_core_command(project_root, ["content", "post", "get", post_id])?;
    let output = block_on(command.capture(b"", GET_DEADLINE, MAXIMUM_OUTPUT_BYTES))?;

    if !output.is_success() {
        return Err(core_failure(output.stderr()));
    }

    serde_json::from_slice(output.stdout()).map_err(invalid_data)
}

/// Persists a post by shelling out to `bezotcorp_project_studio_core`, so a
/// generated draft goes through the same validation and slug-redirect
/// handling as one saved from the studio UI.
pub(crate) fn save_post_via_core(project_root: &Path, editor: &PostEditorState) -> io::Result<()> {
    let command = studio_core_command(project_root, ["content", "post", "save"])?;
    let payload = serde_json::to_vec(editor).map_err(invalid_data)?;
    let output = block_on(command.capture(&payload, SAVE_DEADLINE, MAXIMUM_OUTPUT_BYTES))?;

    if output.is_success() {
        Ok(())
    } else {
        Err(core_failure(output.stderr()))
    }
}

fn core_failure(stderr: &[u8]) -> io::Error {
    io::Error::other(String::from_utf8_lossy(stderr).to_string())
}
