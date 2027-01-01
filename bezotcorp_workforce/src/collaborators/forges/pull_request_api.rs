use std::io;

use serde_json::{Value, json};
use url::Url;

use crate::collaborators::forges::{BASE_BRANCH, ForgeHttp, RepositoryName};

pub(crate) struct PullRequestApi<'a> {
    http: &'a ForgeHttp,
    authorization: String,
}

impl<'a> PullRequestApi<'a> {
    pub(crate) fn new(http: &'a ForgeHttp, authorization: String) -> Self {
        Self {
            http,
            authorization,
        }
    }

    pub(crate) fn find(
        &self,
        upstream: &RepositoryName,
        fork: &RepositoryName,
        branch: &str,
        commit: &str,
    ) -> io::Result<Option<String>> {
        let mut found = None;
        for request in self.list(upstream, "all")? {
            if request["head"]["repo"]["full_name"].as_str() == Some(fork.as_str())
                && request["head"]["ref"].as_str() == Some(branch)
                && request["base"]["repo"]["full_name"].as_str() == Some(upstream.as_str())
                && request["base"]["ref"].as_str() == Some(BASE_BRANCH)
            {
                if request["head"]["sha"].as_str() != Some(commit) {
                    return Err(io::Error::other(
                        "Remote pull request commit differs from mission",
                    ));
                }
                let url = request["html_url"]
                    .as_str()
                    .filter(|url| !url.is_empty())
                    .ok_or_else(|| io::Error::other("Missing pull request URL"))?;
                if found.replace(url.to_string()).is_some() {
                    return Err(io::Error::other(
                        "Multiple pull requests match editorial mission",
                    ));
                }
            }
        }
        Ok(found)
    }

    pub(crate) fn has_open(&self, account: &str, upstream: &RepositoryName) -> io::Result<bool> {
        Ok(self
            .list(upstream, "open")?
            .iter()
            .any(|request| Self::is_owned_by(request, account)))
    }

    pub(crate) fn create(
        &self,
        account: &str,
        upstream: &RepositoryName,
        branch: &str,
        title: &str,
        body: &str,
    ) -> io::Result<String> {
        let response = self.http.post_json(
            &self.endpoint(upstream)?,
            &self.authorization,
            &json!({
                "base": BASE_BRANCH,
                "head": format!("{account}:{branch}"),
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

    fn endpoint(&self, repository: &RepositoryName) -> io::Result<Url> {
        self.http.api_url(&format!("repos/{repository}/pulls"))
    }

    fn list(&self, repository: &RepositoryName, state: &str) -> io::Result<Vec<Value>> {
        let mut requests = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for page in 1..=1000 {
            let mut endpoint = self.endpoint(repository)?;
            endpoint
                .query_pairs_mut()
                .append_pair("state", state)
                .append_pair("page", &page.to_string())
                .append_pair("per_page", "50")
                .append_pair("limit", "50");
            let response = self.http.get_json(&endpoint, &self.authorization)?;
            let batch = response
                .as_array()
                .ok_or_else(|| io::Error::other("Invalid forge pull request response"))?;
            if batch.is_empty() {
                return Ok(requests);
            }
            for request in batch {
                let number = request["number"]
                    .as_u64()
                    .ok_or_else(|| io::Error::other("Missing pull request number"))?;
                if !seen.insert(number) {
                    return Err(io::Error::other(
                        "Forge pull request pagination repeated a record",
                    ));
                }
                requests.push(request.clone());
            }
        }
        Err(io::Error::other(
            "Forge pull request pagination limit exceeded",
        ))
    }

    fn is_owned_by(request: &Value, account: &str) -> bool {
        request["head"]["repo"]["owner"]["login"]
            .as_str()
            .or_else(|| request["head"]["repo"]["owner"]["username"].as_str())
            == Some(account)
    }
}
