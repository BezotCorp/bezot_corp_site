use std::time::Duration;

use bezotcorp_site_communication::{Error, JsonSession, ProcessCommand};
use serde_json::{Value, json};

const DEADLINE: Duration = Duration::from_secs(15);

#[cfg(unix)]
fn echo_command() -> ProcessCommand {
    ProcessCommand::new("cat")
}

#[cfg(windows)]
fn echo_command() -> ProcessCommand {
    ProcessCommand::new("powershell.exe").args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        "while ($null -ne ($line = [Console]::ReadLine())) { [Console]::WriteLine($line); [Console]::Out.Flush() }",
    ])
}

#[tokio::test]
async fn exchanges_multiple_messages() {
    let mut session =
        JsonSession::start(&echo_command(), DEADLINE, 1024).unwrap();

    for index in 0..10 {
        let message = json!({"index": index});

        let reply: Value = session.request(&message).await.unwrap();

        assert_eq!(reply, message);
    }

    session.finish().await.unwrap();
}

#[tokio::test]
async fn rejects_oversized_outgoing_message() {
    let mut session =
        JsonSession::start(&echo_command(), DEADLINE, 8).unwrap();

    let result: bezotcorp_site_communication::Result<Value> =
        session.request(&json!("oversized message")).await;

    assert!(matches!(result, Err(Error::MessageTooLarge(8))));

    let reply: Value = session.request(&json!(1)).await.unwrap();

    assert_eq!(reply, json!(1));

    session.finish().await.unwrap();
}

#[tokio::test]
async fn invalidates_session_after_timeout() {
    #[cfg(unix)]
    let command = ProcessCommand::new("sleep").arg("30");

    #[cfg(windows)]
    let command = ProcessCommand::new("powershell.exe").args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        "Start-Sleep -Seconds 30",
    ]);

    let mut session = JsonSession::start(
        &command,
        Duration::from_millis(100),
        1024,
    )
    .unwrap();

    let result: bezotcorp_site_communication::Result<Value> =
        session.request(&json!({"request": 1})).await;

    assert!(matches!(result, Err(Error::Timeout)));

    let result: bezotcorp_site_communication::Result<Value> =
        session.request(&json!({"request": 2})).await;

    assert!(matches!(result, Err(Error::SessionClosed)));
}

#[tokio::test]
async fn rejects_oversized_incoming_message() {
    #[cfg(unix)]
    let command = ProcessCommand::new("sh").args([
        "-c",
        "printf '1234567890\\n'",
    ]);

    #[cfg(windows)]
    let command = ProcessCommand::new("powershell.exe").args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        "[Console]::WriteLine('1234567890')",
    ]);

    let mut session =
        JsonSession::start(&command, DEADLINE, 8).unwrap();

    let result: bezotcorp_site_communication::Result<Value> = session.receive().await;

    assert!(matches!(result, Err(Error::MessageTooLarge(8))));
}
