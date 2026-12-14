use std::{env, io, path::Path, thread};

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
        let client = RegistryClient::new();

        for (id, tool) in Self::fetch_tools(&client, &file) {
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

    /// Every tool is queried in parallel, and so are its version and its
    /// changelog.
    fn fetch_tools(client: &RegistryClient, current: &VersionsFile) -> Vec<(String, ToolVersions)> {
        let tools = PublishedTool::all();

        thread::scope(|scope| {
            let handles = tools
                .iter()
                .map(|tool| {
                    let previous = current.tools.get(tool.id);
                    scope.spawn(move || {
                        (
                            tool.id.to_string(),
                            Self::fetch_tool(client, tool, previous),
                        )
                    })
                })
                .collect::<Vec<_>>();

            handles
                .into_iter()
                .zip(&tools)
                .map(|(handle, tool)| {
                    handle.join().unwrap_or_else(|_| {
                        eprintln!("versions: {} skipped (refresh panicked)", tool.id);
                        let previous = current.tools.get(tool.id).cloned().unwrap_or_default();
                        (tool.id.to_string(), previous)
                    })
                })
                .collect()
        })
    }

    fn fetch_tool(
        client: &RegistryClient,
        tool: &PublishedTool,
        previous: Option<&ToolVersions>,
    ) -> ToolVersions {
        let (version, changelog) = thread::scope(|scope| {
            let version = scope.spawn(|| client.latest_version(tool));
            let changelog = client.changelog(tool);

            (version.join().ok().flatten(), changelog)
        });

        ToolVersions {
            repository: tool.repository.to_string(),
            version: version.or_else(|| previous.and_then(|previous| previous.version.clone())),
            changelog: changelog
                .or_else(|| previous.map(|previous| previous.changelog.clone()))
                .unwrap_or_default(),
        }
    }
}
