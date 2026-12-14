use std::path::PathBuf;

/// What the assembler tracks in a consuming project.
#[derive(Debug)]
pub(crate) struct ProjectConfig {
    /// Directories whose files are all inputs.
    pub(crate) input_roots: Vec<PathBuf>,
    /// Build configuration files at the project root, copied as is into the
    /// prebuild. They are tracked like any other input, so a change or a
    /// removal always reaches the prebuild.
    pub(crate) build_files: Vec<PathBuf>,
    pub(crate) ignored_paths: Vec<String>,
}

impl ProjectConfig {
    pub(crate) fn default_site_project() -> Self {
        Self {
            input_roots: ["content", "public", "src"].map(PathBuf::from).to_vec(),
            build_files: [
                "package.json",
                "pnpm-lock.yaml",
                "index.html",
                "eslint.config.js",
                "tsconfig.json",
                "tsconfig.app.json",
                "tsconfig.node.json",
                "vite.config.ts",
            ]
            .map(PathBuf::from)
            .to_vec(),
            ignored_paths: vec![
                ".git/".to_string(),
                "node_modules/".to_string(),
                "dist/".to_string(),
                "prebuild/".to_string(),
                "target/".to_string(),
            ],
        }
    }
}
