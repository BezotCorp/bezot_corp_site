use std::io;
use std::path::Path;
use std::time::Duration;

use bezotcorp_site_common::{
    PostEditorState, invalid_data,
};
use bezotcorp_site_communication::{
    ProcessCommand, block_on, locate_executable,
};

const STUDIO_CORE_ENV: &str = "BEZOTCORP_PROJECT_STUDIO_CORE";
const STUDIO_CORE_BINARY: &str = "bezotcorp_project_studio_core";

const SAVE_DEADLINE: Duration = Duration::from_secs(15 * 60);
const MAXIMUM_OUTPUT_BYTES: usize = 64 * 1024 * 1024;

fn studio_core_command<const N: usize>(
    project_root: &Path,
    args: [&str; N],
) -> io::Result<ProcessCommand> {
    Ok(
        ProcessCommand::new(locate_executable(STUDIO_CORE_ENV, STUDIO_CORE_BINARY)?)
            .arg(project_root)
            .args(args),
    )
}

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
