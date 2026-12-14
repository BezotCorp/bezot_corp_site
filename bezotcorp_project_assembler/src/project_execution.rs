use std::io;
use std::path::Path;

use bezotcorp_site_common::CommandMode;
use bezotcorp_site_filesystem::{Directory, RelativePath};

use crate::assembly::AssemblyReport;
use crate::publication_files::PublicationFiles;
use crate::check_input::CheckInput;
use crate::confined_directory::reject_symbolic_links;
use crate::external_command::{run_pnpm, serve_pnpm};
use crate::dist_snapshot::DistSnapshot;
use crate::output_checks::OutputChecks;
use crate::output_invariants::OutputInvariants;
use crate::render_engine::RenderEngine;
use crate::site_finalizer::SiteFinalizer;

/// `content/versions.json`, relative to the project root.
pub(crate) const VERSIONS_FILE: &str = "content/versions.json";

pub(crate) fn execute(
    mode: CommandMode,
    report: &AssemblyReport,
    port: Option<u16>,
) -> io::Result<()> {
    match mode {
        CommandMode::Dev => run_dev(report, port),
        CommandMode::Production => {
            let publication = PublicationFiles::from_environment()?;
            prepare_final_site(report, publication.as_ref())
        }
    }
}

/// Builds the site from the prebuild, renders it, finalizes the production
/// files and checks them. Everything reads the prebuild only.
fn prepare_final_site(
    report: &AssemblyReport,
    publication_files: Option<&PublicationFiles>,
) -> io::Result<()> {
    let project_root = report.project_root();
    let prebuild_root = project_root.join("prebuild");
    let dist_dir = prebuild_root.join("dist");

    run_pnpm(&prebuild_root, &["install", "--frozen-lockfile"])?;
    run_pnpm(&prebuild_root, &["exec", "oxlint", "--deny-warnings", "."])?;
    run_pnpm(&prebuild_root, &["exec", "tsc", "-b"])?;
    run_pnpm(&prebuild_root, &["exec", "vite", "build"])?;
    run_pnpm(
        &prebuild_root,
        &[
            "exec",
            "vite",
            "build",
            "--ssr",
            "assembled/entry-server.tsx",
            "--outDir",
            "dist/server",
            "--emptyOutDir",
            "false",
        ],
    )?;

    // The server bundle only exists to be rendered: it is removed whether the
    // render succeeded or not, and a render failure is reported first.
    let rendered = RenderEngine::render(&prebuild_root);
    let cleanup = remove_server_bundle(&prebuild_root);
    let manifest = rendered?;
    cleanup?;

    let (routes, publication) = SiteFinalizer::finalize(
        &dist_dir,
        &manifest,
        report.content(),
        publication_files,
    )?;
    println!("Prerender complete ({routes} routes)");

    let invariants = OutputInvariants::read(project_root)?;
    let dist = DistSnapshot::read(&dist_dir)?;

    OutputChecks::run(&CheckInput {
        dist: &dist,
        invariants: &invariants,
        content: report.content(),
    })?;

    if let (Some(files), Some(state)) =
        (publication_files, publication.as_ref())
    {
        files.write(state)?;
    }

    Ok(())
}

fn run_dev(report: &AssemblyReport, port: Option<u16>) -> io::Result<()> {
    prepare_final_site(report, None)?;

    let prebuild_root = report.project_root().join("prebuild");
    let port_argument = port.map(|port| port.to_string());
    let mut arguments = vec!["exec", "vite", "preview"];
    if let Some(port_argument) = &port_argument {
        // --strictPort makes a taken port a hard failure instead of Vite
        // silently picking another one, which callers that need a
        // predictable URL (the studio's preview feature) rely on.
        arguments.extend(["--port", port_argument, "--strictPort"]);
    }

    serve_pnpm(&prebuild_root, &arguments)
}

fn remove_server_bundle(prebuild_root: &Path) -> io::Result<()> {
    let prebuild = Directory::open(prebuild_root)?;
    let server = RelativePath::new("dist/server")?;

    reject_symbolic_links(&prebuild, &server, "production output")?;

    if prebuild.entry_kind(&server)?.is_some() {
        prebuild.remove_directory_tree(&server)?;
    }

    Ok(())
}
