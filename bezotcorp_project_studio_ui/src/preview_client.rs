use std::{
    ffi::OsString,
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream},
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use bezotcorp_site_common::{Locale, PageEditorState, PostEditorState};
use bezotcorp_site_communication::{ManagedService, block_on};

use crate::studio_core_runner::studio_core_process;

/// Must match `bezotcorp_project_studio_core::preview_runner::PREVIEW_PORT`.
/// Duplicated rather than shared: it only crosses the subprocess boundary
/// as a number baked into the preview URL, the same way other wire shapes
/// are duplicated per crate instead of centralized in `common`.
const PREVIEW_PORT: u16 = 4174;

/// Delivering the draft to the preview process is immediate.
const INPUT_DEADLINE: Duration = Duration::from_secs(10);

const PORT_PROBE_TIMEOUT: Duration = Duration::from_millis(500);

/// The preview owns its service: closing the last handle to it stops the
/// preview and everything it started.
#[derive(Debug, Clone)]
pub(crate) struct PreviewSession {
    service: Arc<Mutex<ManagedService>>,
    pub(crate) url_fr: String,
    pub(crate) url_en: String,
}

/// Mirrors `bezotcorp_project_studio_core::preview_runner::preview_route`.
fn preview_route(locale: &str, slug: &str) -> String {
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

pub(crate) fn start_post_preview(
    project_root: &Path,
    editor: &PostEditorState,
) -> io::Result<PreviewSession> {
    let source = serde_json::to_vec(editor)?;
    let service = spawn_preview(
        project_root,
        &["content".into(), "post".into(), "preview".into()],
        &source,
    )?;

    wait_until_ready(
        service,
        editor.locale(Locale::French).slug(),
        editor.locale(Locale::English).slug(),
    )
}

pub(crate) fn start_page_preview(
    project_root: &Path,
    editor: &PageEditorState,
) -> io::Result<PreviewSession> {
    let source = serde_json::to_vec(editor)?;
    let service = spawn_preview(
        project_root,
        &["content".into(), "page".into(), "preview".into()],
        &source,
    )?;

    wait_until_ready(
        service,
        editor.locale(Locale::French).slug(),
        editor.locale(Locale::English).slug(),
    )
}

/// Stops the whole process tree the preview started (studio_core, the
/// assembler, pnpm, Vite) and waits for it to end. The service is the leader of
/// its own process group and everything it runs stays in that group: nested
/// commands never create groups of their own.
pub(crate) fn stop_preview(session: &PreviewSession) -> io::Result<()> {
    let mut service = session
        .service
        .lock()
        .unwrap_or_else(PoisonError::into_inner);

    Ok(block_on(service.stop())?)
}

fn spawn_preview(
    project_root: &Path,
    args: &[OsString],
    stdin_source: &[u8],
) -> io::Result<ManagedService> {
    // Whatever already answers on the preview port is not this preview: it
    // would make a failed start look like a ready one.
    if port_answers() {
        return Err(io::Error::new(
            io::ErrorKind::AddrInUse,
            format!(
                "le port {PREVIEW_PORT} est déjà utilisé par un autre service ; arrêtez-le avant de lancer l’aperçu"
            ),
        ));
    }

    let command = studio_core_process(project_root, args)?;

    Ok(block_on(ManagedService::start(
        &command,
        stdin_source,
        INPUT_DEADLINE,
    ))?)
}

/// The preview reruns the full production pipeline (install, eslint, tsc,
/// two Vite builds, React render, Rust finalization and checks) before Vite Preview binds
/// the port — measured at ~15-30s with a warm cache, but slower under CPU
/// contention, so the ceiling here is generous rather than tight.
const READY_TIMEOUT: Duration = Duration::from_secs(300);

/// Ready means the preview port answers while the service started for this
/// preview is still running.
fn wait_until_ready(
    service: ManagedService,
    french_slug: &str,
    english_slug: &str,
) -> io::Result<PreviewSession> {
    let service = Arc::new(Mutex::new(service));
    let deadline = Instant::now() + READY_TIMEOUT;

    while Instant::now() < deadline {
        let exited = service
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .try_wait()?
            .is_some();

        if exited {
            return Err(io::Error::other(
                "le processus d’aperçu s’est arrêté avant d’être prêt (voir les vérifications du site)",
            ));
        }

        if port_answers() {
            return Ok(PreviewSession {
                service,
                url_fr: format!(
                    "http://localhost:{PREVIEW_PORT}{}",
                    preview_route(bezotcorp_site_common::FRENCH_LOCALE, french_slug)
                ),
                url_en: format!(
                    "http://localhost:{PREVIEW_PORT}{}",
                    preview_route(bezotcorp_site_common::ENGLISH_LOCALE, english_slug)
                ),
            });
        }

        std::thread::sleep(Duration::from_millis(300));
    }

    let mut service = service.lock().unwrap_or_else(PoisonError::into_inner);

    block_on(service.stop())?;

    Err(io::Error::other(
        "l’aperçu n’a pas démarré à temps (délai de 300 s dépassé)",
    ))
}

/// Vite resolves `localhost` to either address family.
fn port_answers() -> bool {
    [
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(Ipv6Addr::LOCALHOST),
    ]
    .into_iter()
    .any(|address| {
        TcpStream::connect_timeout(&SocketAddr::new(address, PREVIEW_PORT), PORT_PROBE_TIMEOUT)
            .is_ok()
    })
}
