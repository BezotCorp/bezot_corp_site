use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bezotcorp_site_communication::{
    HeaderMap, HeaderName, HeaderValue, HttpClient, ProcessCommand,
    ProcessOutput, block_on, locate_executable,
};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use serde_json::{Value, json};
use url::Url;

use crate::collaborators::forges::{
    ForgeAuthentication, ForgeConfiguration, ForgeKind, GitHubAppClaims,
};

const DEADLINE: Duration = Duration::from_secs(30 * 60);
const MAXIMUM_OUTPUT_BYTES: usize = 16 * 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
const MAXIMUM_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

pub(crate) struct Forge {
    root: PathBuf,
    configuration: ForgeConfiguration,
    account: String,
    token_cache: Mutex<Option<(String, Instant)>>,
}

impl Forge {
    pub(crate) fn open(
        root: &Path,
        configuration: &ForgeConfiguration,
        account: &str,
    ) -> io::Result<Self> {
        if account.trim().is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Missing forge account",
            ));
        }

        Ok(Self {
            root: root.canonicalize()?,
            configuration: configuration.clone(),
            account: account.trim().to_string(),
            token_cache: Mutex::new(None),
        })
    }

    pub(crate) fn verify_account(&self) -> io::Result<()> {
        let actual = if self.uses_github_cli() {
            self.gh(&["api", "user", "--jq", ".login"])?
        } else if let ForgeAuthentication::GitHubApp {
            app_id_environment,
            private_key_environment,
            installation_id,
        } = self.configuration.authentication()
        {
            self.github_app_installation_account(
                app_id_environment,
                private_key_environment,
                *installation_id,
            )?
        } else {
            let response = self.get_json(&self.user_endpoint()?)?;

            response["login"]
                .as_str()
                .or_else(|| response["username"].as_str())
                .ok_or_else(|| io::Error::other("Missing forge account login"))?
                .to_string()
        };

        if actual != self.account {
            return Err(io::Error::other(
                "Unexpected authenticated forge account",
            ));
        }

        Ok(())
    }

    pub(crate) fn matches_remote(
        &self,
        remote: &str,
        repository: &str,
    ) -> io::Result<bool> {
        validate_repository(repository)?;

        let base = self.configuration.base_url();
        let host = base.host_str().ok_or_else(|| {
            io::Error::other("Forge base URL has no host")
        })?;

        let https = format!(
            "{}/{}",
            base.as_str().trim_end_matches('/'),
            repository,
        );

        let _ = host;

        Ok([
            https.clone(),
            format!("{https}.git"),
        ]
        .iter()
        .any(|expected| expected == remote))
    }

    pub(crate) fn find_pull_request(
        &self,
        upstream: &str,
        branch: &str,
    ) -> io::Result<Option<String>> {
        validate_repository(upstream)?;

        if self.uses_github_cli() {
            let result = self.gh(&[
                "pr", "list", "--repo", upstream,
                "--author", &self.account,
                "--head", branch,
                "--base", "dev",
                "--state", "all",
                "--json", "url,headRepositoryOwner",
            ])?;

            let requests: Vec<Value> =
                serde_json::from_str(&result).map_err(io::Error::other)?;

            for request in requests {
                if request["headRepositoryOwner"]["login"].as_str()
                    == Some(self.account.as_str())
                {
                    return Ok(request["url"].as_str().map(str::to_string));
                }
            }

            return Ok(None);
        }

        let requests = self.list_pull_requests(upstream, "all")?;

        for request in requests {
            if self.matches_pull_request(&request, branch, "dev") {
                let url = request["html_url"]
                    .as_str()
                    .or_else(|| request["url"].as_str())
                    .ok_or_else(|| io::Error::other("Missing pull request URL"))?;

                return Ok(Some(url.to_string()));
            }
        }

        Ok(None)
    }

    pub(crate) fn has_open_pull_request(
        &self,
        upstream: &str,
    ) -> io::Result<bool> {
        validate_repository(upstream)?;

        if self.uses_github_cli() {
            let result = self.gh(&[
                "pr", "list", "--repo", upstream,
                "--author", &self.account,
                "--state", "open", "--limit", "1",
                "--json", "number",
            ])?;

            let requests: Vec<Value> =
                serde_json::from_str(&result).map_err(io::Error::other)?;

            return Ok(!requests.is_empty());
        }

        Ok(self
            .list_pull_requests(upstream, "open")?
            .iter()
            .any(|request| self.pull_request_owner(request)))
    }

    pub(crate) fn create_pull_request(
        &self,
        upstream: &str,
        branch: &str,
        title: &str,
        body: &str,
    ) -> io::Result<String> {
        validate_repository(upstream)?;
        self.verify_account()?;

        let head = format!("{}:{branch}", self.account);

        if self.uses_github_cli() {
            return self.gh(&[
                "pr", "create", "--repo", upstream,
                "--base", "dev", "--head", &head,
                "--title", title, "--body", body,
            ]);
        }

        let endpoint = self.pull_requests_endpoint(upstream)?;
        let response = self.post_json(
            &endpoint,
            &json!({
                "base": "dev",
                "head": head,
                "title": title,
                "body": body,
            }),
        )?;

        response["html_url"]
            .as_str()
            .or_else(|| response["url"].as_str())
            .map(str::to_string)
            .ok_or_else(|| io::Error::other("Missing created pull request URL"))
    }

    fn uses_github_cli(&self) -> bool {
        self.configuration.kind() == ForgeKind::GitHub
            && matches!(
                self.configuration.authentication(),
                ForgeAuthentication::GitHubCli
            )
    }

    fn user_endpoint(&self) -> io::Result<Url> {
        match self.configuration.kind() {
            ForgeKind::GitHub => Url::parse("https://api.github.com/user")
                .map_err(io::Error::other),
            ForgeKind::Gitea => self.api_url("user"),
        }
    }

    fn pull_requests_endpoint(&self, repository: &str) -> io::Result<Url> {
        match self.configuration.kind() {
            ForgeKind::GitHub => Url::parse(&format!(
                "https://api.github.com/repos/{repository}/pulls",
            )).map_err(io::Error::other),
            ForgeKind::Gitea => self.api_url(&format!(
                "repos/{repository}/pulls",
            )),
        }
    }

    fn list_pull_requests(
        &self,
        repository: &str,
        state: &str,
    ) -> io::Result<Vec<Value>> {
        let mut endpoint = self.pull_requests_endpoint(repository)?;
        endpoint.query_pairs_mut().append_pair("state", state);

        let value = self.get_json(&endpoint)?;
        value.as_array().cloned().ok_or_else(|| {
            io::Error::other("Invalid forge pull request response")
        })
    }

    fn matches_pull_request(
        &self,
        request: &Value,
        branch: &str,
        base: &str,
    ) -> bool {
        self.pull_request_owner(request)
            && request["head"]["ref"].as_str() == Some(branch)
            && request["base"]["ref"].as_str() == Some(base)
    }

    fn pull_request_owner(&self, request: &Value) -> bool {
        request["head"]["repo"]["owner"]["login"].as_str()
            .or_else(|| request["head"]["repo"]["owner"]["username"].as_str())
            == Some(self.account.as_str())
    }

    fn api_url(&self, path: &str) -> io::Result<Url> {
        let mut base = self.configuration.base_url().clone();
        let normalized = base.path().trim_end_matches('/');
        base.set_path(&format!("{normalized}/api/v1/{path}"));
        base.set_query(None);
        base.set_fragment(None);
        Ok(base)
    }

    fn get_json(&self, url: &Url) -> io::Result<Value> {
        let headers = self.headers()?;
        let client = self.client()?;

        block_on(async {
            client
                .get(url.as_str(), headers)
                .await?
                .require_success()?
                .into_json()
        })
        .map_err(io::Error::from)
    }

    fn post_json(&self, url: &Url, body: &Value) -> io::Result<Value> {
        let headers = self.headers()?;
        let client = self.client()?;

        block_on(async {
            client
                .post_json(url.as_str(), headers, body)
                .await?
                .require_success()?
                .into_json()
        })
        .map_err(io::Error::from)
    }

    pub(crate) fn git_remote(
        &self,
        args: &[&str],
    ) -> io::Result<String> {
        let token = self.authentication_token()?;

        let username = match self.configuration.authentication() {
            ForgeAuthentication::GitHubApp { .. } => {
                "x-access-token"
            }
            _ => self.account.as_str(),
        };

        let helper =
            "!f() { printf 'username=%s\\n' \"$BEZOTCORP_GIT_USERNAME\"; printf 'password=%s\\n' \"$BEZOTCORP_GIT_TOKEN\"; }; f";

        let command = ProcessCommand::new(
            locate_executable("BEZOTCORP_GIT", "git")?,
        )
        .args([
            "-c",
            "credential.helper=",
            "-c",
            helper,
            "-c",
            "credential.useHttpPath=true",
        ])
        .args(args)
        .current_dir(&self.root)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("BEZOTCORP_GIT_USERNAME", username)
        .env("BEZOTCORP_GIT_TOKEN", &token);

        let output = block_on(command.capture(
            b"",
            DEADLINE,
            MAXIMUM_OUTPUT_BYTES,
        ))?;

        if !output.is_success() {
            return Err(io::Error::other(format!(
                "git failed: {}",
                String::from_utf8_lossy(output.stderr()).trim(),
            )));
        }

        String::from_utf8(output.into_stdout())
            .map(|value| value.trim().to_string())
            .map_err(io::Error::other)
    }

    fn headers(&self) -> io::Result<HeaderMap> {
        let token = self.authentication_token()?;

        let prefix = match self.configuration.kind() {
            ForgeKind::GitHub => "Bearer",
            ForgeKind::Gitea => "token",
        };

        self.headers_with_authorization(&format!(
            "{prefix} {token}",
        ))
    }

    fn headers_with_authorization(
        &self,
        authorization: &str,
    ) -> io::Result<HeaderMap> {
        let mut headers = HeaderMap::new();

        headers.insert(
            HeaderName::from_static("authorization"),
            HeaderValue::from_str(authorization)
                .map_err(io::Error::other)?,
        );

        headers.insert(
            HeaderName::from_static("accept"),
            HeaderValue::from_static("application/json"),
        );

        if self.configuration.kind() == ForgeKind::GitHub {
            headers.insert(
                HeaderName::from_static("x-github-api-version"),
                HeaderValue::from_static("2022-11-28"),
            );
        }

        Ok(headers)
    }

    fn authentication_token(&self) -> io::Result<String> {
        match self.configuration.authentication() {
            ForgeAuthentication::GitHubCli => {
                let token = self.gh(&["auth", "token"])?;

                if token.trim().is_empty() {
                    return Err(io::Error::other(
                        "GitHub CLI returned an empty authentication token",
                    ));
                }

                Ok(token)
            }

            ForgeAuthentication::TokenEnvironment { variable } => {
                let token = env::var(variable).map_err(|_| {
                    io::Error::other(format!(
                        "Missing forge token in environment variable {variable}",
                    ))
                })?;

                if token.trim().is_empty() {
                    return Err(io::Error::other(
                        "Empty forge authentication token",
                    ));
                }

                Ok(token.trim().to_string())
            }

            ForgeAuthentication::GitHubApp {
                app_id_environment,
                private_key_environment,
                installation_id,
            } => self.github_app_token(
                app_id_environment,
                private_key_environment,
                *installation_id,
            ),
        }
    }

    fn github_app_installation_account(
        &self,
        app_id_environment: &str,
        private_key_environment: &str,
        installation_id: u64,
    ) -> io::Result<String> {
        let jwt = self.github_app_jwt(
            app_id_environment,
            private_key_environment,
        )?;

        let endpoint = Url::parse(&format!(
            "https://api.github.com/app/installations/{installation_id}",
        )).map_err(io::Error::other)?;

        let headers = self.headers_with_authorization(
            &format!("Bearer {jwt}"),
        )?;
        let client = self.client()?;

        let response: Value = block_on(async {
            client
                .get(endpoint.as_str(), headers)
                .await?
                .require_success()?
                .into_json()
        })
        .map_err(io::Error::from)?;

        response["account"]["login"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| {
                io::Error::other(
                    "GitHub App installation has no account login",
                )
            })
    }

    fn github_app_jwt(
        &self,
        app_id_environment: &str,
        private_key_environment: &str,
    ) -> io::Result<String> {
        let app_id = env::var(app_id_environment).map_err(|_| {
            io::Error::other(format!(
                "Missing GitHub App id in {app_id_environment}",
            ))
        })?;

        let private_key = env::var(private_key_environment).map_err(|_| {
            io::Error::other(format!(
                "Missing GitHub App private key in {private_key_environment}",
            ))
        })?.replace("\\n", "\n");

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_secs();

        encode(
            &Header::new(Algorithm::RS256),
            &GitHubAppClaims::new(
                now.saturating_sub(60),
                now.saturating_add(9 * 60),
                app_id.trim(),
            ),
            &EncodingKey::from_rsa_pem(private_key.as_bytes())
                .map_err(io::Error::other)?,
        ).map_err(io::Error::other)
    }

    fn github_app_token(
        &self,
        app_id_environment: &str,
        private_key_environment: &str,
        installation_id: u64,
    ) -> io::Result<String> {
        {
            let cache = self.token_cache
                .lock()
                .unwrap_or_else(PoisonError::into_inner);

            if let Some((token, valid_until)) = cache.as_ref()
                && Instant::now() < *valid_until
            {
                return Ok(token.clone());
            }
        }

        let jwt = self.github_app_jwt(
            app_id_environment,
            private_key_environment,
        )?;

        let endpoint = Url::parse(&format!(
            "https://api.github.com/app/installations/{installation_id}/access_tokens",
        )).map_err(io::Error::other)?;

        let headers = self.headers_with_authorization(
            &format!("Bearer {jwt}"),
        )?;

        let client = self.client()?;
        let response: Value = block_on(async {
            client
                .post_json(endpoint.as_str(), headers, &json!({}))
                .await?
                .require_success()?
                .into_json()
        })
        .map_err(io::Error::from)?;

        let token = response["token"]
            .as_str()
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| {
                io::Error::other(
                    "GitHub App installation token response is missing token",
                )
            })?
            .to_string();

        let mut cache = self.token_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner);

        *cache = Some((
            token.clone(),
            Instant::now() + Duration::from_secs(50 * 60),
        ));

        Ok(token)
    }

    fn client(&self) -> io::Result<HttpClient> {
        HttpClient::new(
            "bezotcorp_workforce",
            CONNECT_TIMEOUT,
            REQUEST_TIMEOUT,
            MAXIMUM_RESPONSE_BYTES,
        ).map_err(io::Error::other)
    }

    fn gh(&self, args: &[&str]) -> io::Result<String> {
        let output = self.execute(
            "BEZOTCORP_GH",
            "gh",
            args,
        )?;

        String::from_utf8(output.into_stdout())
            .map(|value| value.trim().to_string())
            .map_err(io::Error::other)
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

fn validate_repository(repository: &str) -> io::Result<()> {
    let Some((owner, name)) = repository.split_once('/') else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Forge repository must be owner/name",
        ));
    };

    let valid = |value: &str| {
        !value.is_empty()
            && value.bytes().all(|byte| {
                byte.is_ascii_alphanumeric()
                    || matches!(byte, b'-' | b'_' | b'.')
            })
    };

    if !valid(owner) || !valid(name) || name.contains("..") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid forge repository name",
        ));
    }

    Ok(())
}
