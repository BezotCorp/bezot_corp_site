use std::io;
use std::path::Path;
use std::time::Duration;

use bezotcorp_site_common::{invalid_data, PostEditorState};
use bezotcorp_site_communication::{block_on, locate_executable, ProcessCommand};

const EXECUTABLE_ENV: &str = "BEZOTCORP_PROJECT_STUDIO_CORE";
const EXECUTABLE: &str = "bezotcorp_project_studio_core";

const SAVE_DEADLINE: Duration = Duration::from_secs(15 * 60);
const MAXIMUM_OUTPUT_BYTES: usize = 64 * 1024 * 1024;

pub(crate) struct StudioCore<'a> {
    project_root: &'a Path,
}

impl<'a> StudioCore<'a> {
    pub(crate) fn new(project_root: &'a Path) -> Self {
        Self { project_root }
    }

    pub(crate) fn save_post(&self, editor: &PostEditorState) -> io::Result<()> {
        let command = ProcessCommand::new(locate_executable(EXECUTABLE_ENV, EXECUTABLE)?)
            .arg(self.project_root)
            .args(["content", "post", "save"]);

        let payload = serde_json::to_vec(editor).map_err(invalid_data)?;
        let output = block_on(command.capture(&payload, SAVE_DEADLINE, MAXIMUM_OUTPUT_BYTES))?;

        if output.is_success() {
            Ok(())
        } else {
            Err(io::Error::other(
                String::from_utf8_lossy(output.stderr()).to_string(),
            ))
        }
    }
}
