/// Where the latest version of a published tool is announced.
pub(crate) enum ToolRegistry {
    Crate {
        name: &'static str,
    },
    Extension {
        publisher: &'static str,
        name: &'static str,
    },
}

/// A tool published by the site's owner, whose latest version and changelog
/// are shown on the site.
pub(crate) struct PublishedTool {
    pub(crate) id: &'static str,
    pub(crate) repository: &'static str,
    pub(crate) registry: ToolRegistry,
}

impl PublishedTool {
    pub(crate) fn all() -> Vec<Self> {
        vec![
            Self {
                id: "standardizer",
                repository: "BezotCorp/standardizer",
                registry: ToolRegistry::Crate {
                    name: "standardizer",
                },
            },
            Self {
                id: "standardizer-common",
                repository: "BezotCorp/standardizer-common",
                registry: ToolRegistry::Crate {
                    name: "standardizer-common",
                },
            },
            Self {
                id: "standardizer-generate-data",
                repository: "BezotCorp/standardizer-generate-data",
                registry: ToolRegistry::Crate {
                    name: "standardizer-generate-data",
                },
            },
            Self {
                id: "bezotcorp-ai",
                repository: "BezotCorp/vscode-extension-ai",
                registry: ToolRegistry::Extension {
                    publisher: "bezotcorp",
                    name: "bezotcorp-ai",
                },
            },
        ]
    }
}
