use std::io;
use std::path::Path;
use std::time::Duration;

use serde_json::json;

use bezotcorp_site_common::{
    PostEditorState, invalid_data,
};
use bezotcorp_site_communication::{
    ProcessCommand, block_on, locate_executable,
};

const EXECUTABLE_ENV: &str = "BEZOTCORP_PROJECT_EDITORIAL_AI";
const EXECUTABLE: &str = "bezotcorp_project_editorial_ai";

const DEADLINE: Duration = Duration::from_secs(30 * 60);
const MAXIMUM_OUTPUT_BYTES: usize = 1024 * 1024;

pub(crate) fn generate_editorial(
    project_root: &Path,
    model: &str,
    author: &str,
    persona: Option<&str>,
    topic: Option<&str>,
) -> io::Result<PostEditorState> {
    let request = json!({
        "model": model,
        "author": author,
        "persona": persona,
        "topic": topic,
    });

    let payload = serde_json::to_vec(&request)
        .map_err(invalid_data)?;

    let command = ProcessCommand::new(
        locate_executable(EXECUTABLE_ENV, EXECUTABLE)?,
    )
    .arg(project_root)
    .arg("editorial-json");

    let output = block_on(command.capture(
        &payload,
        DEADLINE,
        MAXIMUM_OUTPUT_BYTES,
    ))?;

    if !output.is_success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(output.stderr())
                .trim()
                .to_string(),
        ));
    }

    serde_json::from_slice(output.stdout())
        .map_err(invalid_data)
}
