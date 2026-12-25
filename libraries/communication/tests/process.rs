use std::time::Duration;

use bezotcorp_site_communication::{Error, ProcessCommand};

const DEADLINE: Duration = Duration::from_secs(15);

#[cfg(unix)]
fn command(script: &str) -> ProcessCommand {
    ProcessCommand::new("sh").args(["-c", script])
}

#[cfg(windows)]
fn command(script: &str) -> ProcessCommand {
    ProcessCommand::new("powershell.exe").args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        script,
    ])
}

#[tokio::test]
async fn captures_both_output_streams() {
    #[cfg(unix)]
    let process = command("printf output; printf diagnostic >&2");

    #[cfg(windows)]
    let process = command(
        "[Console]::Write('output'); [Console]::Error.Write('diagnostic')",
    );

    let output = process
        .capture(b"", DEADLINE, 1024)
        .await
        .unwrap();

    assert!(output.is_success());
    assert_eq!(output.stdout(), b"output");
    assert_eq!(output.stderr(), b"diagnostic");
}

#[tokio::test]
async fn preserves_unsuccessful_exit_status() {
    let output = command("exit 7")
        .capture(b"", DEADLINE, 1024)
        .await
        .unwrap();

    assert_eq!(output.exit_code(), Some(7));
    assert!(matches!(
        output.require_success(),
        Err(Error::ProcessFailed(_)),
    ));
}

#[tokio::test]
async fn bounds_process_output() {
    #[cfg(unix)]
    let process = command("printf 1234567890");

    #[cfg(windows)]
    let process = command("[Console]::Write('1234567890')");

    assert!(matches!(
        process.capture(b"", DEADLINE, 4).await,
        Err(Error::MessageTooLarge(4)),
    ));
}

#[tokio::test]
async fn sends_input_and_receives_output() {
    #[cfg(unix)]
    let process = ProcessCommand::new("cat");

    #[cfg(windows)]
    let process = command(
        "[Console]::Write([Console]::In.ReadToEnd())",
    );

    let output = process
        .capture(b"communication", DEADLINE, 1024)
        .await
        .unwrap();

    assert_eq!(output.stdout(), b"communication");
}

#[tokio::test]
async fn terminates_process_on_timeout() {
    #[cfg(unix)]
    let process = ProcessCommand::new("sleep").arg("30");

    #[cfg(windows)]
    let process = command("Start-Sleep -Seconds 30");

    assert!(matches!(
        process.capture(b"", Duration::from_millis(100), 1024).await,
        Err(Error::Timeout),
    ));
}
