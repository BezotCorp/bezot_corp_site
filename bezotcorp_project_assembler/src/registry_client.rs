use std::{io, time::Duration};

use bezotcorp_site_communication::{ACCEPT, HeaderMap, HeaderValue, HttpClient};
use serde_json::{Value, json};

use crate::{
    changelog_parser::ChangelogParser,
    changelog_release::ChangelogRelease,
    published_tool::{PublishedTool, ToolRegistry},
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(4);
/// The largest answer expected: a repository changelog.
const MAXIMUM_RESPONSE_BYTES: usize = 8 * 1024 * 1024;
const USER_AGENT: &str = "version-refresh/1.0";
const MARKETPLACE_QUERY_URL: &str =
    "https://marketplace.visualstudio.com/_apis/public/gallery/extensionquery";
const MARKETPLACE_ACCEPT: &str = "application/json;api-version=3.0-preview.1";

/// Asks the public registries and the tools' repositories for the latest
/// version and the changelog of a published tool.
pub(crate) struct RegistryClient {
    http: HttpClient,
    changelog_parser: ChangelogParser,
}

impl RegistryClient {
    pub(crate) fn new() -> io::Result<Self> {
        Ok(Self {
            http: HttpClient::new(
                USER_AGENT,
                CONNECT_TIMEOUT,
                REQUEST_TIMEOUT,
                MAXIMUM_RESPONSE_BYTES,
            )?,
            changelog_parser: ChangelogParser::new(),
        })
    }

    /// The first registry that answers wins; a failing registry only logs.
    pub(crate) async fn latest_version(&self, tool: &PublishedTool) -> Option<String> {
        let label = format!("{} version", tool.id);

        match &tool.registry {
            ToolRegistry::Crate { name } => report(&label, self.crate_version(name).await),
            ToolRegistry::Extension { publisher, name } => {
                let marketplace = report(&label, self.marketplace_version(publisher, name).await);

                match marketplace {
                    Some(version) => Some(version),
                    None => report(&label, self.open_vsx_version(publisher, name).await),
                }
            }
        }
    }

    pub(crate) async fn changelog(&self, tool: &PublishedTool) -> Option<Vec<ChangelogRelease>> {
        report(
            &format!("{} changelog", tool.id),
            self.repository_changelog(tool.repository).await,
        )
    }

    async fn crate_version(&self, name: &str) -> io::Result<Option<String>> {
        let data = self
            .get_json(&format!("https://crates.io/api/v1/crates/{name}"))
            .await?;
        let krate = &data["crate"];

        Ok(string_at(&krate["max_stable_version"]).or_else(|| string_at(&krate["newest_version"])))
    }

    async fn marketplace_version(
        &self,
        publisher: &str,
        name: &str,
    ) -> io::Result<Option<String>> {
        let query = json!({
            "filters": [{ "criteria": [{ "filterType": 7, "value": format!("{publisher}.{name}") }] }],
            "flags": 914,
        });
        let mut headers = HeaderMap::new();

        headers.insert(ACCEPT, HeaderValue::from_static(MARKETPLACE_ACCEPT));

        let data: Value = self
            .http
            .post_json(MARKETPLACE_QUERY_URL, headers, &query)
            .await?
            .require_success()?
            .into_json()?;

        Ok(string_at(
            &data["results"][0]["extensions"][0]["versions"][0]["version"],
        ))
    }

    async fn open_vsx_version(&self, publisher: &str, name: &str) -> io::Result<Option<String>> {
        let data = self
            .get_json(&format!("https://open-vsx.org/api/{publisher}/{name}"))
            .await?;

        Ok(string_at(&data["version"]))
    }

    async fn repository_changelog(
        &self,
        repository: &str,
    ) -> io::Result<Option<Vec<ChangelogRelease>>> {
        let url = format!("https://raw.githubusercontent.com/{repository}/main/CHANGELOG.md");
        let markdown = self
            .http
            .get(&url, HeaderMap::new())
            .await?
            .require_success()?
            .into_text()?;
        let releases = self.changelog_parser.parse(&markdown);

        Ok((!releases.is_empty()).then_some(releases))
    }

    async fn get_json(&self, url: &str) -> io::Result<Value> {
        Ok(self
            .http
            .get(url, HeaderMap::new())
            .await?
            .require_success()?
            .into_json()?)
    }
}

fn string_at(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// Logs a failed attempt and turns it into "no answer".
fn report<T>(label: &str, result: io::Result<Option<T>>) -> Option<T> {
    match result {
        Ok(value) => value,
        Err(error) => {
            eprintln!("versions: {label}: {error}");
            None
        }
    }
}
