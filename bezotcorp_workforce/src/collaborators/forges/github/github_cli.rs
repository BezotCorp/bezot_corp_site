use std::{io, path::PathBuf};

use bezotcorp_site_communication::{locate_executable, ProcessCommand};
use crate::collaborators::forges::ProcessText;

pub(crate) struct GitHubCli {
    root: PathBuf,
    host: String,
}

impl GitHubCli {
    pub(crate) fn new(root: PathBuf, host: &str) -> Self {
        Self {
            root,
            host: host.to_string(),
        }
    }

    pub(crate) fn token(&self) -> io::Result<String> {
        let token = self.run(&["auth", "token"])?;

        if token.trim().is_empty() {
            return Err(io::Error::other(
                "GitHub CLI returned an empty authentication token",
            ));
        }

        Ok(token)
    }

    pub(crate) fn authenticated_account(&self) -> io::Result<String> {
        self.run(&["api", "user", "--jq", ".login"])
    }

    fn run(&self, args: &[&str]) -> io::Result<String> {
        let command = ProcessCommand::new(locate_executable("BEZOTCORP_GH", "gh")?)
            .args(args)
            .current_dir(&self.root)
            .env("GH_HOST", &self.host)
            .env("GH_DEBUG", "");

        ProcessText::new(command, "gh").run()
    }

}
