use std::{io, time::Duration};

use serde_json::{Value, json};

use crate::{
    changelog_parser::ChangelogParser,
    changelog_release::ChangelogRelease,
    published_tool::{PublishedTool, ToolRegistry},
};

const TIMEOUT: Duration = Duration::from_secs(4);
const USER_AGENT: &str = "version-refresh/1.0";
const MARKETPLACE_QUERY_URL: &str =
    "https://marketplace.visualstudio.com/_apis/public/gallery/extensionquery";

/// Asks the public registries and the tools' repositories for the latest
/// version and the changelog of a published tool.
pub(crate) struct RegistryClient {
    agent: ureq::Agent,
    changelog_parser: ChangelogParser,
}

impl RegistryClient {
    pub(crate) fn new() -> Self {
        Self {
            agent: ureq::AgentBuilder::new()
                .timeout(TIMEOUT)
                .user_agent(USER_AGENT)
                .build(),
            changelog_parser: ChangelogParser::new(),
        }
    }

    /// The first registry that answers wins; a failing registry only logs.
    pub(crate) fn latest_version(&self, tool: &PublishedTool) -> Option<String> {
        let label = format!("{} version", tool.id);

        match &tool.registry {
            ToolRegistry::Crate { name } => {
                first_success(&label, &[&|| self.crate_version(name)])
            }
            ToolRegistry::Extension { publisher, name } => first_success(
                &label,
                &[
                    &|| self.marketplace_version(publisher, name),
                    &|| self.open_vsx_version(publisher, name),
                ],
            ),
        }
    }

    pub(crate) fn changelog(&self, tool: &PublishedTool) -> Option<Vec<ChangelogRelease>> {
        first_success(
            &format!("{} changelog", tool.id),
            &[&|| self.repository_changelog(tool.repository)],
        )
    }

    fn crate_version(&self, name: &str) -> io::Result<Option<String>> {
        let data = self.get_json(&format!("https://crates.io/api/v1/crates/{name}"))?;
        let krate = &data["crate"];

        Ok(string_at(&krate["max_stable_version"]).or_else(|| string_at(&krate["newest_version"])))
    }

    fn marketplace_version(&self, publisher: &str, name: &str) -> io::Result<Option<String>> {
        let query = json!({
            "filters": [{ "criteria": [{ "filterType": 7, "value": format!("{publisher}.{name}") }] }],
            "flags": 914,
        });
        let data = self
            .agent
            .post(MARKETPLACE_QUERY_URL)
            .set("Accept", "application/json;api-version=3.0-preview.1")
            .send_json(query)
            .map_err(io::Error::other)?
            .into_json::<Value>()?;

        Ok(string_at(&data["results"][0]["extensions"][0]["versions"][0]["version"]))
    }

    fn open_vsx_version(&self, publisher: &str, name: &str) -> io::Result<Option<String>> {
        let data = self.get_json(&format!("https://open-vsx.org/api/{publisher}/{name}"))?;

        Ok(string_at(&data["version"]))
    }

    fn repository_changelog(&self, repository: &str) -> io::Result<Option<Vec<ChangelogRelease>>> {
        let url = format!("https://raw.githubusercontent.com/{repository}/main/CHANGELOG.md");
        let markdown = self
            .agent
            .get(&url)
            .call()
            .map_err(io::Error::other)?
            .into_string()?;
        let releases = self.changelog_parser.parse(&markdown);

        Ok((!releases.is_empty()).then_some(releases))
    }

    fn get_json(&self, url: &str) -> io::Result<Value> {
        self.agent
            .get(url)
            .call()
            .map_err(io::Error::other)?
            .into_json::<Value>()
    }
}

fn string_at(value: &Value) -> Option<String> {
    value.as_str().filter(|text| !text.is_empty()).map(str::to_string)
}

fn first_success<T>(label: &str, attempts: &[&dyn Fn() -> io::Result<Option<T>>]) -> Option<T> {
    for attempt in attempts {
        match attempt() {
            Ok(Some(value)) => return Some(value),
            Ok(None) => {}
            Err(error) => eprintln!("versions: {label}: {error}"),
        }
    }

    None
}
