use std::{io, path::PathBuf};

use bezotcorp_site_communication::{locate_executable, ProcessCommand};
use serde_json::Value;

use crate::collaborators::forges::{ProcessText, RepositoryName, BASE_BRANCH};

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

    pub(crate) fn find_pull_request(
        &self,
        account: &str,
        upstream: &RepositoryName,
        branch: &str,
    ) -> io::Result<Option<String>> {
        let result = self.run(&[
            "pr",
            "list",
            "--repo",
            upstream.as_str(),
            "--author",
            account,
            "--head",
            branch,
            "--base",
            BASE_BRANCH,
            "--state",
            "all",
            "--json",
            "url,headRepositoryOwner",
        ])?;

        for request in Self::parse_list(&result)? {
            if request["headRepositoryOwner"]["login"].as_str() == Some(account) {
                return Ok(request["url"].as_str().map(str::to_string));
            }
        }

        Ok(None)
    }

    pub(crate) fn has_open_pull_request(
        &self,
        account: &str,
        upstream: &RepositoryName,
    ) -> io::Result<bool> {
        let result = self.run(&[
            "pr",
            "list",
            "--repo",
            upstream.as_str(),
            "--author",
            account,
            "--state",
            "open",
            "--limit",
            "1",
            "--json",
            "number",
        ])?;

        Ok(!Self::parse_list(&result)?.is_empty())
    }

    pub(crate) fn create_pull_request(
        &self,
        account: &str,
        upstream: &RepositoryName,
        branch: &str,
        title: &str,
        body: &str,
    ) -> io::Result<String> {
        let head = format!("{account}:{branch}");

        self.run(&[
            "pr",
            "create",
            "--repo",
            upstream.as_str(),
            "--base",
            BASE_BRANCH,
            "--head",
            &head,
            "--title",
            title,
            "--body",
            body,
        ])
    }

    fn run(&self, args: &[&str]) -> io::Result<String> {
        let command = ProcessCommand::new(locate_executable("BEZOTCORP_GH", "gh")?)
            .args(args)
            .current_dir(&self.root)
            .env("GH_HOST", &self.host);

        ProcessText::new(command, "gh").run()
    }

    fn parse_list(output: &str) -> io::Result<Vec<Value>> {
        serde_json::from_str(output).map_err(io::Error::other)
    }
}
