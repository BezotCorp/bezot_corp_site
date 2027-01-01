use std::{
    env, io,
    path::{Path, PathBuf},
};

use crate::collaborators::{
    BASE_BRANCH, ContributionTarget, Forge, GitCommand, Mission, RepositoryName,
};
use crate::invalid_input::invalid_input;

pub(crate) struct Repository {
    root: PathBuf,
    upstream: RepositoryName,
    fork: RepositoryName,
    account: String,
    git_name: String,
    git_email: String,
    git_signing_key_environment: String,
    forge: Forge,
    git_command: GitCommand,
}

impl Repository {
    pub(crate) fn open(
        root: &Path,
        target: &ContributionTarget,
        git_name: &str,
    ) -> io::Result<Self> {
        let upstream = target.upstream();
        let fork = target.fork();
        let account = target.account();
        let git_email = target.git_email()?;
        let git_signing_key_environment = target.git_signing_key_environment()?;
        let forge_configuration = target.forge();
        let root = root.canonicalize()?;
        let git_command = GitCommand::new(root.clone());
        let forge = Forge::open(&root, forge_configuration, account)?;

        if git_name.trim().is_empty()
            || git_email.trim().is_empty()
            || git_signing_key_environment.trim().is_empty()
        {
            return Err(invalid_input("Incomplete collaborator Git identity"));
        }

        let repository = Self {
            root,
            upstream: RepositoryName::parse(upstream)?,
            fork: RepositoryName::parse(fork)?,
            account: account.to_string(),
            git_name: git_name.trim().to_string(),
            git_email: git_email.trim().to_string(),
            git_signing_key_environment: git_signing_key_environment.trim().to_string(),
            forge,
            git_command,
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

        let remote = self.git(&["remote", "get-url", "upstream"])?;

        self.forge
            .git_remote(&remote, &self.upstream, &["fetch", "upstream", BASE_BRANCH])?;
        self.git(&["switch", "--detach", &format!("upstream/{BASE_BRANCH}")])?;

        Ok(())
    }

    pub(crate) fn ensure_branch(&self, branch: &str, base: &str) -> io::Result<()> {
        self.validate_branch(branch)?;

        let current = self.git(&["branch", "--show-current"])?;

        if current == branch {
            return Ok(());
        }

        self.require_clean()?;

        let reference = format!("refs/heads/{branch}");

        let output = self.git(&["for-each-ref", "--format=%(refname)", &reference])?;

        if output.lines().any(|line| line == reference) {
            self.git(&["switch", branch])?;
        } else {
            self.git(&["switch", "--create", branch, base])?;
        }

        Ok(())
    }

    pub(crate) fn require_commit(&self, expected: &str) -> io::Result<()> {
        let current = self.git(&["rev-parse", "HEAD"])?;

        if current != expected {
            return Err(io::Error::other("Mission commit does not match HEAD"));
        }

        self.require_clean()
    }

    pub(crate) fn find_pull_request(
        &self,
        branch: &str,
        commit: &str,
    ) -> io::Result<Option<String>> {
        self.validate_branch(branch)?;
        self.forge
            .find_pull_request(&self.upstream, &self.fork, branch, commit)
    }

    pub(crate) fn require_clean(&self) -> io::Result<()> {
        let status = self.git(&["status", "--porcelain", "--untracked-files=all"])?;

        if !status.is_empty() {
            return Err(io::Error::other("Collaborator working tree is not clean"));
        }

        Ok(())
    }

    pub(crate) fn has_open_pull_request(&self) -> io::Result<bool> {
        self.forge.has_open_pull_request(&self.upstream)
    }

    fn content_status(
        &self,
        content_root: &Path,
        date: &str,
        article_id: &str,
    ) -> io::Result<(String, String, Vec<u8>)> {
        let content_root = content_root.canonicalize()?;

        let relative = content_root
            .strip_prefix(&self.root)
            .map_err(io::Error::other)?;

        if relative.file_name().and_then(|name| name.to_str()) != Some("content") {
            return Err(io::Error::other("Invalid editorial content directory"));
        }

        let relative = relative
            .to_str()
            .ok_or_else(|| io::Error::other("Content path is not UTF-8"))?;

        let relative = relative.replace('\\', "/");

        let document = format!("{relative}/blog/posts/{date}/{article_id}.json",);

        let index = format!("{relative}/blog/index.json");

        let status = self.git_raw(&[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--no-renames",
        ])?;

        Ok((document, index, status))
    }

    /// An interrupted preparation may leave only the two mission files dirty.
    pub(crate) fn require_preparable(
        &self,
        branch: &str,
        base: &str,
        content_root: &Path,
        date: &str,
        article_id: &str,
    ) -> io::Result<()> {
        self.require_branch(branch)?;
        if self.head()? != base {
            return Err(io::Error::other("Editorial preparation base changed"));
        }
        let (document, index, status) = self.content_status(content_root, date, article_id)?;
        for entry in status
            .split(|byte| *byte == 0)
            .filter(|entry| !entry.is_empty())
        {
            let path = entry
                .get(3..)
                .ok_or_else(|| io::Error::other("Invalid Git status entry"))?;
            if path != document.as_bytes() && path != index.as_bytes() {
                return Err(io::Error::other(
                    "Unexpected modification during editorial preparation",
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn prepare_content(
        &self,
        branch: &str,
        content_root: &Path,
        date: &str,
        article_id: &str,
    ) -> io::Result<String> {
        self.require_branch(branch)?;

        let (document, index, status) = self.content_status(content_root, date, article_id)?;

        let mut document_changed = false;
        let mut index_changed = false;

        for entry in status.split(|byte| *byte == 0) {
            if entry.is_empty() {
                continue;
            }

            let path = entry
                .get(3..)
                .ok_or_else(|| io::Error::other("Invalid Git status entry"))?;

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
            return Err(io::Error::other("Incomplete editorial contribution"));
        }

        self.git(&["add", "--", &document, &index])?;

        let changes = self.git(&["diff", "--cached", "--no-renames", "--name-status", "--"])?;

        let mut expected = [format!("A\t{document}"), format!("M\t{index}")];

        expected.sort();

        let mut actual: Vec<_> = changes.lines().collect();
        actual.sort();

        if actual.len() != expected.len()
            || !actual
                .iter()
                .zip(&expected)
                .all(|(actual, expected)| *actual == expected)
        {
            return Err(io::Error::other("Unexpected staged editorial changes"));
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
            return Err(io::Error::other("Editorial branch changed before commit"));
        }

        if self.git(&["write-tree"])? != tree {
            return Err(io::Error::other("Editorial index changed before commit"));
        }

        self.git(&["diff", "--quiet", "--"])?;

        let untracked = self.git_raw(&["ls-files", "--others", "--exclude-standard", "-z"])?;

        if !untracked.is_empty() {
            return Err(io::Error::other("Unexpected untracked editorial files"));
        }

        let signing_key = env::var(&self.git_signing_key_environment).map_err(|_| {
            io::Error::other(format!(
                "Missing Git signing key in {}",
                self.git_signing_key_environment,
            ))
        })?;

        if signing_key.trim().is_empty() {
            return Err(io::Error::other("Empty collaborator Git signing key"));
        }

        let user_name = format!("user.name={}", self.git_name,);

        let user_email = format!("user.email={}", self.git_email,);

        let signing_key = format!("user.signingkey={}", signing_key.trim(),);

        self.git(&[
            "-c",
            &user_name,
            "-c",
            &user_email,
            "-c",
            &signing_key,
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
        mission: &Mission,
        commit: &str,
        content_root: &Path,
    ) -> io::Result<()> {
        let branch = mission.branch();

        let base = mission
            .base_commit()
            .ok_or_else(|| io::Error::other("Editorial mission has no recorded base commit"))?;

        let tree = mission
            .prepared_tree()
            .ok_or_else(|| io::Error::other("Missing prepared editorial tree"))?;

        let title = mission.commit_title();
        let body = mission.commit_body();
        self.require_branch(branch)?;
        self.require_commit(commit)?;
        self.validate_commit_title(title)?;

        let parents = self.git(&["show", "-s", "--format=%P", commit])?;

        if parents != base {
            return Err(io::Error::other("Unexpected editorial commit ancestry"));
        }

        let subject = self.git(&["show", "-s", "--format=%s", commit])?;

        if subject != title {
            return Err(io::Error::other("Unexpected editorial commit title"));
        }

        let recorded_body = self.git(&["show", "-s", "--format=%b", commit])?;
        if recorded_body.trim_end() != body.trim_end() {
            return Err(io::Error::other("Unexpected editorial commit body"));
        }

        let commit_identity =
            self.git(&["show", "-s", "--format=%an%x00%ae%x00%cn%x00%ce", commit])?;

        let fields = commit_identity.split('\0').collect::<Vec<_>>();

        if fields.as_slice()
            != [
                self.git_name.as_str(),
                self.git_email.as_str(),
                self.git_name.as_str(),
                self.git_email.as_str(),
            ]
        {
            return Err(io::Error::other(
                "Editorial commit Git identity does not match collaborator",
            ));
        }

        let signature = self.git(&["cat-file", "commit", commit])?;

        let headers = signature.split("\n\n").next().unwrap_or_default();

        if !headers
            .lines()
            .any(|line| line.starts_with("gpgsig ") || line.starts_with("gpgsig-sha256 "))
        {
            return Err(io::Error::other("Editorial commit is not signed"));
        }

        let content_root = content_root.canonicalize()?;

        let relative = content_root
            .strip_prefix(&self.root)
            .map_err(io::Error::other)?;

        let relative = relative
            .to_str()
            .ok_or_else(|| io::Error::other("Content path is not UTF-8"))?;

        let versions = format!("{}/versions.json", relative.replace('\\', "/"),);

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

            let content = self.git_raw(&["cat-file", "blob", &object])?;

            serde_json::from_slice::<serde_json::Value>(&content).map_err(io::Error::other)?;
        }

        Ok(())
    }

    pub(crate) fn push(&self, branch: &str, commit: &str) -> io::Result<()> {
        self.require_branch(branch)?;
        self.require_commit(commit)?;
        self.verify_remotes()?;
        self.verify_account()?;

        let reference = format!("refs/heads/{branch}");
        let refspec = format!("{commit}:{reference}");
        let remote = self.git(&["remote", "get-url", "--push", "origin"])?;

        self.forge
            .git_remote(&remote, &self.fork, &["push", &remote, &refspec])?;

        self.require_remote_commit(&remote, branch, commit)
    }

    pub(crate) fn create_pull_request(
        &self,
        branch: &str,
        commit: &str,
        title: &str,
        body: &str,
    ) -> io::Result<String> {
        self.require_branch(branch)?;
        self.require_commit(commit)?;
        self.verify_remotes()?;
        self.verify_account()?;

        let remote = self.git(&["remote", "get-url", "--push", "origin"])?;
        self.require_remote_commit(&remote, branch, commit)?;

        self.forge
            .create_pull_request(&self.upstream, branch, title, body)
    }

    fn require_remote_commit(&self, remote: &str, branch: &str, commit: &str) -> io::Result<()> {
        let reference = format!("refs/heads/{branch}");
        let remote_head = self.forge.git_remote(
            remote,
            &self.fork,
            &["ls-remote", "--refs", remote, &reference],
        )?;

        if remote_head != format!("{commit}\t{reference}") {
            return Err(io::Error::other(
                "Remote editorial branch does not match mission commit",
            ));
        }

        Ok(())
    }

    fn require_branch(&self, branch: &str) -> io::Result<()> {
        self.validate_branch(branch)?;

        let current = self.git(&["branch", "--show-current"])?;

        if current != branch {
            return Err(io::Error::other("Unexpected collaborator working branch"));
        }

        Ok(())
    }

    fn validate_branch(&self, branch: &str) -> io::Result<()> {
        let suffix = branch
            .strip_prefix("content/")
            .ok_or_else(|| io::Error::other("Invalid editorial branch prefix"))?;

        if suffix.is_empty()
            || !suffix
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        {
            return Err(io::Error::other("Invalid editorial branch name"));
        }

        self.git(&["check-ref-format", "--branch", branch])?;

        Ok(())
    }

    fn validate_commit_title(&self, title: &str) -> io::Result<()> {
        let valid_prefix = ["feat: ", "fix: ", "chore: "].iter().any(|prefix| {
            title
                .strip_prefix(prefix)
                .is_some_and(|value| !value.trim().is_empty())
        });

        if !valid_prefix || title.contains(['\n', '\r']) {
            return Err(io::Error::other("Invalid commit title"));
        }

        Ok(())
    }

    fn verify_remotes(&self) -> io::Result<()> {
        let upstream = self.git(&["remote", "get-url", "--all", "upstream"])?;

        let origin = self.git(&["remote", "get-url", "--all", "origin"])?;

        let push = self.git(&["remote", "get-url", "--push", "--all", "origin"])?;

        if !self.forge.matches_remote(&upstream, &self.upstream)?
            || !self.forge.matches_remote(&origin, &self.fork)?
            || !self.forge.matches_remote(&push, &self.fork)?
            || self.fork == self.upstream
        {
            return Err(io::Error::other("Unexpected collaborator Git remotes"));
        }

        if !self.fork.belongs_to(&self.account) {
            return Err(io::Error::other("Fork does not belong to the collaborator"));
        }

        Ok(())
    }

    fn verify_account(&self) -> io::Result<()> {
        self.forge.verify_account()
    }

    fn git(&self, args: &[&str]) -> io::Result<String> {
        self.git_command.text(args)
    }

    fn git_raw(&self, args: &[&str]) -> io::Result<Vec<u8>> {
        self.git_command.raw(args)
    }
}
