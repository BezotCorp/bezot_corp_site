use std::io;

use serde_json::{json, Value};
use url::Url;

use crate::collaborators::forges::{ForgeHttp, RepositoryName, BASE_BRANCH};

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
        account: &str,
        upstream: &RepositoryName,
        branch: &str,
    ) -> io::Result<Option<String>> {
        for request in self.list(upstream, "all")? {
            if Self::is_owned_by(&request, account)
                && request["head"]["ref"].as_str() == Some(branch)
                && request["base"]["ref"].as_str() == Some(BASE_BRANCH)
            {
                let url = request["html_url"]
                    .as_str()
                    .or_else(|| request["url"].as_str())
                    .ok_or_else(|| io::Error::other("Missing pull request URL"))?;

                return Ok(Some(url.to_string()));
            }
        }

        Ok(None)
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
        let mut endpoint = self.endpoint(repository)?;
        endpoint.query_pairs_mut().append_pair("state", state);

        self.http
            .get_json(&endpoint, &self.authorization)?
            .as_array()
            .cloned()
            .ok_or_else(|| io::Error::other("Invalid forge pull request response"))
    }

    fn is_owned_by(request: &Value, account: &str) -> bool {
        request["head"]["repo"]["owner"]["login"]
            .as_str()
            .or_else(|| request["head"]["repo"]["owner"]["username"].as_str())
            == Some(account)
    }
}
