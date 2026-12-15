use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use bezotcorp_site_communication::{
    ProcessCommand, ProcessOutput, block_on, locate_executable,
};

use crate::collaborators::forges::{Forge, ForgeConfiguration};

const DEADLINE: Duration = Duration::from_secs(30 * 60);
const MAXIMUM_OUTPUT_BYTES: usize = 16 * 1024 * 1024;

pub(crate) struct Repository {
    root: PathBuf,
    upstream: String,
    fork: String,
    account: String,
    forge: Forge,
}

impl Repository {
    pub(crate) fn open(
        root: &Path,
        upstream: &str,
        fork: &str,
        account: &str,
        forge_configuration: &ForgeConfiguration,
    ) -> io::Result<Self> {
        let root = root.canonicalize()?;
        let forge = Forge::open(
            &root,
            forge_configuration,
            account,
        )?;

        let repository = Self {
            root,
            upstream: upstream.to_string(),
            fork: fork.to_string(),
            account: account.to_string(),
            forge,
        };

        repository.verify_remotes()?;
        repository.verify_account()?;

        Ok(repository)
    }

    pub(crate) fn head(&self) -> io::Result<String> {
        self.git(&["rev-parse", "--verify", "HEAD"])
    }

    pub(crate) fn synchronize(&self) -> io::Result<()> {
        self.require_clean()?;
        self.verify_remotes()?;

        self.forge.git_remote(&[
            "fetch",
            "upstream",
            "dev",
        ])?;
        self.git(&["switch", "--detach", "upstream/dev"])?;

        Ok(())
    }

    pub(crate) fn ensure_branch(
        &self,
        branch: &str,
        base: &str,
    ) -> io::Result<()> {
        self.validate_branch(branch)?;

        let current = self.git(&["branch", "--show-current"])?;

        if current == branch {
            return Ok(());
        }

        self.require_clean()?;

        let reference = format!("refs/heads/{branch}");

        let output = self.git(&[
            "for-each-ref",
            "--format=%(refname)",
            &reference,
        ])?;

        if output.lines().any(|line| line == reference) {
            self.git(&["switch", branch])?;
        } else {
            self.git(&[
                "switch",
                "--create",
                branch,
                base,
            ])?;
        }

        Ok(())
    }

    pub(crate) fn require_commit(
        &self,
        expected: &str,
    ) -> io::Result<()> {
        let current = self.git(&["rev-parse", "HEAD"])?;

        if current != expected {
            return Err(io::Error::other(
                "Mission commit does not match HEAD",
            ));
        }

        self.require_clean()
    }

    pub(crate) fn find_pull_request(
        &self,
        branch: &str,
    ) -> io::Result<Option<String>> {
        self.validate_branch(branch)?;
        self.forge.find_pull_request(&self.upstream, branch)
    }

    pub(crate) fn require_clean(&self) -> io::Result<()> {
        let status = self.git(&[
            "status",
            "--porcelain",
            "--untracked-files=all",
        ])?;

        if !status.is_empty() {
            return Err(io::Error::other(
                "Collaborator working tree is not clean",
            ));
        }

        Ok(())
    }

    pub(crate) fn has_open_pull_request(
        &self,
    ) -> io::Result<bool> {
        self.forge.has_open_pull_request(&self.upstream)
    }

    pub(crate) fn prepare_content(
        &self,
        branch: &str,
        content_root: &Path,
        date: &str,
        article_id: &str,
    ) -> io::Result<String> {
        self.require_branch(branch)?;

        let content_root = content_root.canonicalize()?;

        let relative = content_root
            .strip_prefix(&self.root)
            .map_err(io::Error::other)?;

        if relative.file_name().and_then(|name| name.to_str())
            != Some("content")
        {
            return Err(io::Error::other(
                "Invalid editorial content directory",
            ));
        }

        let relative = relative.to_str().ok_or_else(|| {
            io::Error::other("Content path is not UTF-8")
        })?;

        let relative = relative.replace('\\', "/");

        let document = format!(
            "{relative}/blog/posts/{date}/{article_id}.json",
        );

        let index = format!("{relative}/blog/index.json");

        let status = self.git_raw(&[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--no-renames",
        ])?;

        let mut document_changed = false;
        let mut index_changed = false;

        for entry in status.split(|byte| *byte == 0) {
            if entry.is_empty() {
                continue;
            }

            let path = entry.get(3..).ok_or_else(|| {
                io::Error::other("Invalid Git status entry")
            })?;

            if path == document.as_bytes() {
                document_changed = true;
            } else if path == index.as_bytes() {
                index_changed = true;
            } else {
                return Err(io::Error::other(format!(
                    "Unexpected editorial modification: {}",
                    String::from_utf8_lossy(path),
                )));
            }
        }

        if !document_changed || !index_changed {
            return Err(io::Error::other(
                "Incomplete editorial contribution",
            ));
        }

        self.git(&["add", "--", &document, &index])?;

        let changes = self.git(&[
            "diff",
            "--cached",
            "--no-renames",
            "--name-status",
            "--",
        ])?;

        let mut expected = [
            format!("A\t{document}"),
            format!("M\t{index}"),
        ];

        expected.sort();

        let mut actual: Vec<_> = changes.lines().collect();
        actual.sort();

        if actual.len() != expected.len()
            || !actual.iter().zip(&expected)
                .all(|(actual, expected)| *actual == expected)
        {
            return Err(io::Error::other(
                "Unexpected staged editorial changes",
            ));
        }

        self.git(&["write-tree"])
    }

    pub(crate) fn commit_prepared(
        &self,
        branch: &str,
        base: &str,
        tree: &str,
        title: &str,
        body: &str,
    ) -> io::Result<String> {
        self.require_branch(branch)?;
        self.validate_commit_title(title)?;

        if self.head()? != base {
            return Err(io::Error::other(
                "Editorial branch changed before commit",
            ));
        }

        if self.git(&["write-tree"])? != tree {
            return Err(io::Error::other(
                "Editorial index changed before commit",
            ));
        }

        self.git(&["diff", "--quiet", "--"])?;

        let untracked = self.git_raw(&[
            "ls-files",
            "--others",
            "--exclude-standard",
            "-z",
        ])?;

        if !untracked.is_empty() {
            return Err(io::Error::other(
                "Unexpected untracked editorial files",
            ));
        }

        self.git(&[
            "commit",
            "-S",
            "-m",
            title,
            "-m",
            body,
        ])?;

        self.head()
    }

    pub(crate) fn verify_contribution(
        &self,
        branch: &str,
        base: &str,
        tree: &str,
        commit: &str,
        title: &str,
        content_root: &Path,
    ) -> io::Result<()> {
        self.require_branch(branch)?;
        self.require_commit(commit)?;
        self.validate_commit_title(title)?;

        let parents = self.git(&[
            "show",
            "-s",
            "--format=%P",
            commit,
        ])?;

        if parents != base {
            return Err(io::Error::other(
                "Unexpected editorial commit ancestry",
            ));
        }

        let subject = self.git(&[
            "show",
            "-s",
            "--format=%s",
            commit,
        ])?;

        if subject != title {
            return Err(io::Error::other(
                "Unexpected editorial commit title",
            ));
        }

        let signature = self.git(&[
            "cat-file",
            "commit",
            commit,
        ])?;

        let headers = signature.split("\n\n")
            .next()
            .unwrap_or_default();

        if !headers.lines().any(|line| {
            line.starts_with("gpgsig ")
                || line.starts_with("gpgsig-sha256 ")
        }) {
            return Err(io::Error::other(
                "Editorial commit is not signed",
            ));
        }

        let content_root = content_root.canonicalize()?;

        let relative = content_root
            .strip_prefix(&self.root)
            .map_err(io::Error::other)?;

        let relative = relative.to_str().ok_or_else(|| {
            io::Error::other("Content path is not UTF-8")
        })?;

        let versions = format!(
            "{}/versions.json",
            relative.replace('\\', "/"),
        );

        let changes = self.git_raw(&[
            "diff",
            "--no-renames",
            "--name-only",
            "-z",
            tree,
            commit,
            "--",
        ])?;

        for path in changes.split(|byte| *byte == 0) {
            if path.is_empty() {
                continue;
            }

            if path != versions.as_bytes() {
                return Err(io::Error::other(format!(
                    "Unexpected modification during commit: {}",
                    String::from_utf8_lossy(path),
                )));
            }

            let object = format!("{commit}:{versions}");

            let content = self.git_raw(&[
                "cat-file",
                "blob",
                &object,
            ])?;

            serde_json::from_slice::<serde_json::Value>(&content)
                .map_err(io::Error::other)?;
        }

        Ok(())
    }

    pub(crate) fn push(
        &self,
        branch: &str,
    ) -> io::Result<()> {
        self.require_branch(branch)?;
        self.verify_remotes()?;
        self.require_clean()?;

        let refspec = format!("HEAD:refs/heads/{branch}");

        self.forge.git_remote(&[
            "push",
            "origin",
            &refspec,
        ])?;

        Ok(())
    }

    pub(crate) fn create_pull_request(
        &self,
        branch: &str,
        title: &str,
        body: &str,
    ) -> io::Result<String> {
        self.require_branch(branch)?;
        self.forge.create_pull_request(
            &self.upstream,
            branch,
            title,
            body,
        )
    }

    fn require_branch(&self, branch: &str) -> io::Result<()> {
        self.validate_branch(branch)?;

        let current = self.git(&["branch", "--show-current"])?;

        if current != branch {
            return Err(io::Error::other(
                "Unexpected collaborator working branch",
            ));
        }

        Ok(())
    }

    fn validate_branch(&self, branch: &str) -> io::Result<()> {
        let suffix = branch.strip_prefix("content/").ok_or_else(|| {
            io::Error::other("Invalid editorial branch prefix")
        })?;

        if suffix.is_empty()
            || !suffix.bytes().all(|byte| {
                byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || byte == b'-'
            })
        {
            return Err(io::Error::other(
                "Invalid editorial branch name",
            ));
        }

        self.git(&["check-ref-format", "--branch", branch])?;

        Ok(())
    }

    fn validate_commit_title(&self, title: &str) -> io::Result<()> {
        let valid_prefix = ["feat: ", "fix: ", "chore: "]
            .iter()
            .any(|prefix| {
                title.strip_prefix(prefix)
                    .is_some_and(|value| !value.trim().is_empty())
            });

        if !valid_prefix || title.contains(['\n', '\r']) {
            return Err(io::Error::other(
                "Invalid commit title",
            ));
        }

        Ok(())
    }

    fn verify_remotes(&self) -> io::Result<()> {
        let upstream = self.git(&[
            "remote", "get-url", "--all", "upstream",
        ])?;

        let origin = self.git(&[
            "remote", "get-url", "--all", "origin",
        ])?;

        let push = self.git(&[
            "remote", "get-url", "--push", "--all", "origin",
        ])?;

        if !self.forge.matches_remote(&upstream, &self.upstream)?
            || !self.forge.matches_remote(&origin, &self.fork)?
            || !self.forge.matches_remote(&push, &self.fork)?
            || self.fork == self.upstream
        {
            return Err(io::Error::other(
                "Unexpected collaborator Git remotes",
            ));
        }

        let expected_owner = format!("{}/", self.account);

        if !self.fork.starts_with(&expected_owner) {
            return Err(io::Error::other(
                "Fork does not belong to the collaborator",
            ));
        }

        Ok(())
    }

    fn verify_account(&self) -> io::Result<()> {
        self.forge.verify_account()
    }

    fn git(&self, args: &[&str]) -> io::Result<String> {
        let output = self.git_raw(args)?;

        String::from_utf8(output)
            .map(|value| value.trim().to_string())
            .map_err(io::Error::other)
    }

    fn git_raw(&self, args: &[&str]) -> io::Result<Vec<u8>> {
        let output = self.execute(
            "BEZOTCORP_GIT",
            "git",
            args,
        )?;

        Ok(output.into_stdout())
    }

    fn execute(
        &self,
        environment: &str,
        program: &str,
        args: &[&str],
    ) -> io::Result<ProcessOutput> {
        let command = ProcessCommand::new(
            locate_executable(environment, program)?,
        )
        .args(args)
        .current_dir(&self.root);

        let output = block_on(command.capture(
            b"",
            DEADLINE,
            MAXIMUM_OUTPUT_BYTES,
        ))?;

        if !output.is_success() {
            return Err(io::Error::other(format!(
                "{program} failed: {}",
                String::from_utf8_lossy(output.stderr()).trim(),
            )));
        }

        Ok(output)
    }
}
