use std::{env, io, path::Path};

use bezotcorp_site_communication::block_on;
use futures_util::future::{join, join_all};

use crate::{
    published_tool::PublishedTool,
    registry_client::RegistryClient,
    versions_file::{ToolVersions, VersionsFile},
};

const OFFLINE_VARIABLE: &str = "VERSIONS_OFFLINE";

/// Refreshes `content/versions.json` from the public registries and from the
/// `CHANGELOG.md` of each tool's repository.
///
/// Design rules: a registry that does not answer keeps the committed value
/// (the file is a versioned fallback), the whole changelog is re-parsed each
/// time (no incremental state), and the file is written only when something
/// really changed. `VERSIONS_OFFLINE=1` skips the network entirely.
pub(crate) struct VersionsRefresher;

impl VersionsRefresher {
    /// Returns whether the file was written.
    fn refresh(versions_file: &Path) -> io::Result<bool> {
        if env::var(OFFLINE_VARIABLE).as_deref() == Ok("1") {
            return Ok(false);
        }

        let mut file = VersionsFile::read_or_default(versions_file);
        let client = RegistryClient::new()?;
        let fetched = block_on(async { Ok(Self::fetch_tools(&client, &file).await) })?;

        for (id, tool) in fetched {
            file.tools.insert(id, tool);
        }

        file.write_if_changed(versions_file)
    }

    /// Refreshes the file without ever failing the caller: when the refresh
    /// cannot complete, the committed file is used as it is.
    pub(crate) fn refresh_keeping_fallback(versions_file: &Path) {
        match Self::refresh(versions_file) {
            Ok(true) => println!("versions: updated {}", versions_file.display()),
            Ok(false) => println!("versions: unchanged"),
            Err(error) => {
                eprintln!("versions: skipped ({error}); using the committed versions.json")
            }
        }
    }

    /// Every tool is queried concurrently, and so are its version and its
    /// changelog.
    async fn fetch_tools(
        client: &RegistryClient,
        current: &VersionsFile,
    ) -> Vec<(String, ToolVersions)> {
        let tools = PublishedTool::all();

        let fetched = join_all(
            tools
                .iter()
                .map(|tool| Self::fetch_tool(client, tool, current.tools.get(tool.id))),
        )
        .await;

        tools
            .iter()
            .map(|tool| tool.id.to_string())
            .zip(fetched)
            .collect()
    }

    async fn fetch_tool(
        client: &RegistryClient,
        tool: &PublishedTool,
        previous: Option<&ToolVersions>,
    ) -> ToolVersions {
        let (version, changelog) = join(client.latest_version(tool), client.changelog(tool)).await;

        ToolVersions {
            repository: tool.repository.to_string(),
            version: version.or_else(|| previous.and_then(|previous| previous.version.clone())),
            changelog: changelog
                .or_else(|| previous.map(|previous| previous.changelog.clone()))
                .unwrap_or_default(),
        }
    }
}
