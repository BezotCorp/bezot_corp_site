mod assembler_state;
mod assembly;
mod asserts;
mod changelog_parser;
mod changelog_release;
mod check_input;
mod confined_directory;
mod content_reader;
mod content_validator;
mod dist_html_page;
mod dist_snapshot;
mod dist_text_file;
mod external_command;
mod html_link;
mod html_page;
mod input_file;
mod input_role;
mod module_specifier_collector;
mod node_render_session;
mod output_check;
mod output_checks;
mod output_file;
mod output_invariants;
mod prebuild_output_path;
mod prebuild_writer;
mod project_config;
mod project_execution;
mod project_file;
mod project_snapshot;
mod publication_files;
mod publication_record;
mod publication_state;
mod published_tool;
mod registry_client;
mod render_engine;
mod render_manifest;
mod rendered_route;
mod route_seo;
mod seo_alternate;
mod site_context;
mod site_finalizer;
mod site_generator;
mod site_urls;
mod source_boundary;
mod state_diff;
mod state_store;
mod string_operations;
mod text_escaping;
mod versions_file;
mod versions_refresher;

use bezotcorp_site_common::CommandMode;
use std::{env, fmt, io, path::PathBuf, process};

use project_execution::execute;
use versions_refresher::VersionsRefresher;

const USAGE: &str = "usage: bezotcorp_project_assembler <project-root> <dev|production> [--port <port>] | <project-root> versions";

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 3 {
        eprintln!("{USAGE}");
        process::exit(1);
    }

    let project_root = match resolve_project_root(&args[1]) {
        Ok(path) => path,
        Err(error) => exit_with_error(error),
    };

    if args[2] == "versions" {
        if args.len() != 3 {
            exit_with_error(USAGE);
        }

        VersionsRefresher::refresh_keeping_fallback(
            &project_root.join(project_execution::VERSIONS_FILE),
        );
        return;
    }

    let mode = match CommandMode::parse(args.get(2).map(String::as_str)) {
        Ok(mode) => mode,
        Err(error) => exit_with_error(error),
    };
    let port = match parse_port_argument(&args[3..]) {
        Ok(port) => port,
        Err(error) => exit_with_error(error),
    };

    if mode == CommandMode::Production {
        VersionsRefresher::refresh_keeping_fallback(
            &project_root.join(project_execution::VERSIONS_FILE),
        );
    }

    let report = match assembly::AssemblyReport::assemble_project(&project_root) {
        Ok(report) => report,
        Err(error) => exit_with_error(error),
    };
    report.print_summary();

    if let Err(error) = execute(mode, &report, port) {
        exit_with_error(error);
    }
}

/// Parses an optional `--port <port>` trailing argument, only meaningful for
/// `dev` (it fixes the port Vite Preview binds to, so a caller that needs a
/// predictable preview URL doesn't have to parse Vite's own log output).
fn parse_port_argument(args: &[String]) -> Result<Option<u16>, String> {
    match args {
        [] => Ok(None),
        [flag, value] if flag == "--port" => value
            .parse::<u16>()
            .map(Some)
            .map_err(|_| format!("invalid --port value \"{value}\"")),
        _ => Err(USAGE.to_string()),
    }
}

/// Resolves `input` against the current directory: the executable does not
/// know where it was built or installed from, only where it is run.
fn resolve_project_root(input: &str) -> io::Result<PathBuf> {
    let given = PathBuf::from(input);

    if bezotcorp_site_filesystem::PathOperations::exists(&given) {
        Ok(given)
    } else {
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("could not find project root '{input}' relative to the current directory"),
        ))
    }
}

fn exit_with_error(error: impl fmt::Display) -> ! {
    eprintln!("error: {error}");
    process::exit(1);
}
