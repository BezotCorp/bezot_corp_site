use std::{io, path::Path, time::Duration};

use bezotcorp_site_communication::locate_executable;

use crate::command_mode::CommandMode;
use crate::process_runner::run_command;

const ASSEMBLER_ENV: &str = "BEZOTCORP_PROJECT_ASSEMBLER";
const ASSEMBLER_BINARY: &str = "bezotcorp_project_assembler";

/// A production assembly installs, builds, renders and checks the site; one
/// that takes longer than this is stuck. `dev` serves the site afterwards and
/// has no deadline.
const PRODUCTION_DEADLINE: Duration = Duration::from_secs(60 * 60);

pub(crate) fn run_assembler(project_root: &Path, mode: CommandMode) -> io::Result<()> {
    run_assembler_with_port(project_root, mode, None)
}

/// `port` fixes the port Vite Preview binds to in `dev` mode (ignored for
/// `production`), so a caller that needs a predictable preview URL — the
/// studio's isolated draft preview — doesn't have to parse Vite's log output.
pub(crate) fn run_assembler_with_port(
    project_root: &Path,
    mode: CommandMode,
    port: Option<u16>,
) -> io::Result<()> {
    let mut args = vec![
        project_root.to_string_lossy().into_owned(),
        mode.assembler_command().to_string(),
    ];

    if let Some(port) = port {
        args.extend(["--port".to_string(), port.to_string()]);
    }

    let deadline = match mode {
        CommandMode::Dev => None,
        CommandMode::Production => Some(PRODUCTION_DEADLINE),
    };

    run_command(
        locate_executable(ASSEMBLER_ENV, ASSEMBLER_BINARY)?,
        args,
        deadline,
    )
}
