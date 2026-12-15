use std::io;
use std::path::{Path, PathBuf};

use bezotcorp_site_communication::{locate_executable, ProcessCommand};
use url::Url;

use crate::collaborators::forges::{
    BasicAuthorization, ForgeAccess, ForgeConfiguration, ForgeHttp, ProcessText, PullRequestApi,
    RepositoryName,
};
use crate::invalid_input::invalid_input;

pub(crate) struct Forge {
    root: PathBuf,
    configuration: ForgeConfiguration,
    account: String,
    http: ForgeHttp,
    access: ForgeAccess,
}

impl Forge {
    pub(crate) fn open(
        root: &Path,
        configuration: &ForgeConfiguration,
        account: &str,
    ) -> io::Result<Self> {
        if account.trim().is_empty() {
            return Err(invalid_input("Missing forge account"));
        }

        let root = root.canonicalize()?;
        let http = ForgeHttp::new(configuration.clone());
        let access = ForgeAccess::open(&root, configuration, &http)?;

        Ok(Self {
            root,
            configuration: configuration.clone(),
            account: account.trim().to_string(),
            http,
            access,
        })
    }

    pub(crate) fn verify_account(&self) -> io::Result<()> {
        let actual = self
            .access
            .authenticated_account(&self.http, self.configuration.kind())?;

        if actual != self.account {
            return Err(io::Error::other("Unexpected authenticated forge account"));
        }

        Ok(())
    }

    pub(crate) fn matches_remote(
        &self,
        remote: &str,
        repository: &RepositoryName,
    ) -> io::Result<bool> {
        let base = self.configuration.base_url();

        if base.host_str().is_none() {
            return Err(io::Error::other("Forge base URL has no host"));
        }

        let https = format!("{}/{}", base.as_str().trim_end_matches('/'), repository);

        Ok(remote == https || remote == format!("{https}.git"))
    }

    pub(crate) fn find_pull_request(
        &self,
        upstream: &RepositoryName,
        branch: &str,
    ) -> io::Result<Option<String>> {
        match self.access.github_cli() {
            Some(cli) => cli.find_pull_request(&self.account, upstream, branch),
            None => self.pull_requests()?.find(&self.account, upstream, branch),
        }
    }

    pub(crate) fn has_open_pull_request(&self, upstream: &RepositoryName) -> io::Result<bool> {
        match self.access.github_cli() {
            Some(cli) => cli.has_open_pull_request(&self.account, upstream),
            None => self.pull_requests()?.has_open(&self.account, upstream),
        }
    }

    pub(crate) fn create_pull_request(
        &self,
        upstream: &RepositoryName,
        branch: &str,
        title: &str,
        body: &str,
    ) -> io::Result<String> {
        self.verify_account()?;

        match self.access.github_cli() {
            Some(cli) => cli.create_pull_request(&self.account, upstream, branch, title, body),
            None => self
                .pull_requests()?
                .create(&self.account, upstream, branch, title, body),
        }
    }

    pub(crate) fn git_remote(
        &self,
        remote: &str,
        repository: &RepositoryName,
        args: &[&str],
    ) -> io::Result<String> {
        if !self.matches_remote(remote, repository)? {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Git remote does not match configured forge repository",
            ));
        }

        let remote_url = Url::parse(remote).map_err(io::Error::other)?;

        if !self
            .configuration
            .allows_authenticated_git_transport(&remote_url)
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Authenticated Git transport requires HTTPS outside loopback",
            ));
        }

        let authorization = BasicAuthorization::new(
            self.access.git_username(&self.account),
            &self.access.token()?,
        )
        .header_line();

        let scoped_header = format!("http.{remote}.extraHeader");
        let loopback_http =
            remote_url.scheme() == "http" && self.configuration.uses_loopback_http();

        let mut command = ProcessCommand::new(locate_executable("BEZOTCORP_GIT", "git")?)
            .args(args)
            .current_dir(&self.root)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env(
                "GIT_CONFIG_COUNT",
                if loopback_http { "4" } else { "3" },
            )
            .env("GIT_CONFIG_KEY_0", "credential.helper")
            .env("GIT_CONFIG_VALUE_0", "")
            .env("GIT_CONFIG_KEY_1", &scoped_header)
            .env("GIT_CONFIG_VALUE_1", &authorization)
            .env("GIT_CONFIG_KEY_2", "http.followRedirects")
            .env("GIT_CONFIG_VALUE_2", "false");

        if loopback_http {
            let scoped_proxy = format!("http.{remote}.proxy");

            command = command
                .env("GIT_CONFIG_KEY_3", scoped_proxy)
                .env("GIT_CONFIG_VALUE_3", "");
        }

        ProcessText::new(command, "git").run()
    }

    fn pull_requests(&self) -> io::Result<PullRequestApi<'_>> {
        Ok(PullRequestApi::new(
            &self.http,
            self.access.authorization(self.configuration.kind())?,
        ))
    }
}
