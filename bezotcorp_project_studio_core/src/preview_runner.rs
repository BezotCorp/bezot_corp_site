use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use bezotcorp_site_filesystem::{Directory, TemporaryDirectory, UnsupportedEntryPolicy};

use crate::assembler_runner::run_assembler_with_port;
use crate::command_mode::CommandMode;

/// Fixed rather than left to Vite's default so a caller can build the
/// preview URL deterministically instead of parsing Vite's log output.
/// Distinct from Vite's own default preview port (4173) so an unrelated
/// `vite preview`/`pnpm dev` session on this machine does not collide with
/// it — `--strictPort` (set in bezotcorp_project_assembler) makes a real
/// collision a loud failure instead of a silently wrong URL.
const PREVIEW_PORT: u16 = 4174;

const PREVIEW_TEMP_PREFIX: &str = "bezotcorp_project_studio_core_preview_";
const EXCLUDED_DIR_NAMES: &[&str] = &["node_modules", "prebuild", "dist", "dist-ssr"];

/// The isolated copy this process previews. Owning it keeps it protected from
/// the cleanup of any other studio instance for as long as this process lives.
static PREVIEW_ROOT: Mutex<Option<TemporaryDirectory>> = Mutex::new(None);

/// Creates an isolated copy of `project_root` under the OS temp directory so
/// a draft can be temporarily marked published there without ever touching
/// the real, tracked `content/` — the copy excludes install/build output
/// directories, which the pipeline regenerates on its own.
///
/// Copies left behind by instances that no longer run are removed first, so a
/// preview killed rather than stopped through the studio leaves at most one
/// stale copy until the next preview starts. The copy of an instance that is
/// still running is never touched.
pub(crate) fn build_preview_root(project_root: &Path) -> io::Result<PathBuf> {
    TemporaryDirectory::remove_abandoned(PREVIEW_TEMP_PREFIX)?;

    let preview = TemporaryDirectory::create(PREVIEW_TEMP_PREFIX)?;

    Directory::open(project_root)?.copy_tree_to(
        preview.directory(),
        |path| {
            !EXCLUDED_DIR_NAMES
                .iter()
                .any(|excluded| path.file_name() == *excluded)
        },
        UnsupportedEntryPolicy::Skip,
    )?;

    let path = preview.path().to_path_buf();

    *PREVIEW_ROOT.lock().unwrap_or_else(PoisonError::into_inner) = Some(preview);

    Ok(path)
}

/// Starts the same "prepare final site then serve it" pipeline the `dev`
/// command uses. Blocks until the preview server (Vite Preview) is killed.
pub(crate) fn run_preview(preview_root: &Path) -> io::Result<()> {
    run_assembler_with_port(preview_root, CommandMode::Dev, Some(PREVIEW_PORT))
}

/// Mirrors `getPathForLocaleAndSlug` in `site/src/application/create-site-runtime.ts`.
pub(crate) fn preview_route(locale: &str, slug: &str) -> String {
    let trimmed_slug = slug.trim_matches('/');
    let path = if trimmed_slug.is_empty() {
        format!("/{locale}")
    } else {
        format!("/{locale}/{trimmed_slug}")
    };

    if path.ends_with('/') {
        path
    } else {
        format!("{path}/")
    }
}
