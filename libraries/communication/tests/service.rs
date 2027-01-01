use std::time::{Duration, Instant};

use bezotcorp_site_communication::{Error, ManagedService, ProcessCommand, block_on};

const DEADLINE: Duration = Duration::from_secs(15);

#[cfg(unix)]
fn long_running() -> ProcessCommand {
    ProcessCommand::new("sleep").arg("60")
}

#[cfg(windows)]
fn long_running() -> ProcessCommand {
    ProcessCommand::new("powershell.exe").args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        "Start-Sleep -Seconds 60",
    ])
}

fn start(command: &ProcessCommand) -> ManagedService {
    block_on(ManagedService::start(command, b"", DEADLINE)).unwrap()
}

#[test]
fn a_synchronous_caller_can_start_observe_and_stop_a_service() {
    let mut service = start(&long_running());

    assert!(service.try_wait().unwrap().is_none());

    block_on(service.stop()).unwrap();

    assert!(service.try_wait().unwrap().is_some());
}

#[test]
fn an_exited_service_is_reported_by_try_wait() {
    #[cfg(unix)]
    let command = ProcessCommand::new("sh").args(["-c", "exit 3"]);

    #[cfg(windows)]
    let command = ProcessCommand::new("powershell.exe").args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        "exit 3",
    ]);

    let mut service = start(&command);
    let started = Instant::now();

    let status = loop {
        if let Some(status) = service.try_wait().unwrap() {
            break status;
        }

        assert!(started.elapsed() < DEADLINE, "the service never exited");
        std::thread::sleep(Duration::from_millis(20));
    };

    assert_eq!(status.code(), Some(3));
}

#[test]
fn rejects_a_zero_startup_deadline() {
    assert!(matches!(
        block_on(ManagedService::start(&long_running(), b"", Duration::ZERO)),
        Err(Error::InvalidConfiguration(_)),
    ));
}

#[cfg(unix)]
#[test]
fn stopping_a_service_terminates_its_descendants() {
    // The shell starts a background descendant and prints its identifier.
    let script = "sleep 60 & echo $! > \"$0\"; wait";
    let marker = std::env::temp_dir().join(format!(
        "bezotcorp_communication_descendant_{}",
        std::process::id()
    ));

    let command = ProcessCommand::new("sh")
        .arg("-c")
        .arg(script)
        .arg(marker.as_os_str());

    let mut service = start(&command);
    let started = Instant::now();

    let descendant = loop {
        if let Ok(text) = read_external_file(&marker)
            && let Ok(identifier) = text.trim().parse::<u32>()
        {
            break identifier;
        }

        assert!(started.elapsed() < DEADLINE, "no descendant was started");
        std::thread::sleep(Duration::from_millis(20));
    };

    let proc_entry = std::path::PathBuf::from(format!("/proc/{descendant}"));

    if !bezotcorp_site_filesystem::PathOperations::exists(&proc_entry) {
        // Platforms without procfs cannot observe the descendant.
        block_on(service.stop()).unwrap();
        let _ = remove_external_file(&marker);
        return;
    }

    block_on(service.stop()).unwrap();

    let stopped = Instant::now();

    while bezotcorp_site_filesystem::PathOperations::exists(&proc_entry) {
        // A terminated process stays visible until its parent reaps it.
        let state = read_external_file(proc_entry.join("stat"))
            .unwrap_or_default();

        if state.contains(") Z") || state.is_empty() {
            break;
        }

        assert!(
            stopped.elapsed() < DEADLINE,
            "the descendant outlived its service",
        );
        std::thread::sleep(Duration::from_millis(20));
    }

    let _ = remove_external_file(&marker);
}

#[cfg(unix)]
fn read_external_file(
    path: impl AsRef<std::path::Path>,
) -> bezotcorp_site_filesystem::Result<String> {
    let (directory, relative) =
        bezotcorp_site_filesystem::open_file_location(path)?;
    bezotcorp_site_filesystem::File::read_string(&directory, &relative)
}

#[cfg(unix)]
fn remove_external_file(
    path: impl AsRef<std::path::Path>,
) -> bezotcorp_site_filesystem::Result<()> {
    let (directory, relative) =
        bezotcorp_site_filesystem::open_file_location(path)?;
    bezotcorp_site_filesystem::File::remove(&directory, &relative)
}
