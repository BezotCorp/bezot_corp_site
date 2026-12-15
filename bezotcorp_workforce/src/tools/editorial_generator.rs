use std::io;
use std::path::Path;
use std::time::Duration;

use serde_json::json;

use bezotcorp_site_common::{invalid_data, PostEditorState};
use bezotcorp_site_communication::{block_on, locate_executable, ProcessCommand};

const EXECUTABLE_ENV: &str = "BEZOTCORP_PROJECT_EDITORIAL_AI";
const EXECUTABLE: &str = "bezotcorp_project_editorial_ai";

const DEADLINE: Duration = Duration::from_secs(30 * 60);
const MAXIMUM_OUTPUT_BYTES: usize = 1024 * 1024;

pub(crate) struct EditorialGenerator<'a> {
    project_root: &'a Path,
    model: &'a str,
    author: &'a str,
    persona: Option<&'a str>,
}

impl<'a> EditorialGenerator<'a> {
    pub(crate) fn new(
        project_root: &'a Path,
        model: &'a str,
        author: &'a str,
        persona: Option<&'a str>,
    ) -> Self {
        Self {
            project_root,
            model,
            author,
            persona,
        }
    }

    pub(crate) fn generate(&self, topic: Option<&str>) -> io::Result<PostEditorState> {
        let request = json!({
            "model": self.model,
            "author": self.author,
            "persona": self.persona,
            "topic": topic,
        });

        let payload = serde_json::to_vec(&request).map_err(invalid_data)?;

        let command = ProcessCommand::new(locate_executable(EXECUTABLE_ENV, EXECUTABLE)?)
            .arg(self.project_root)
            .arg("editorial-json");

        let output = block_on(command.capture(&payload, DEADLINE, MAXIMUM_OUTPUT_BYTES))?;

        if !output.is_success() {
            return Err(io::Error::other(
                String::from_utf8_lossy(output.stderr()).trim().to_string(),
            ));
        }

        serde_json::from_slice(output.stdout()).map_err(invalid_data)
    }
}
