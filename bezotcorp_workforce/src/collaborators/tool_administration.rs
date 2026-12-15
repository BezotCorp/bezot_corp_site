use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;

use serde_json::{Value, json};

use crate::collaborators::{
    Registry,
    assignment::Assignment,
    attention::Attention,
    tool_request_store::ToolRequestStore,
};
use crate::tools::{ToolRegistry, combined_catalog};

pub(crate) fn describe_tools(
    team: &Registry,
    key: &str,
) -> io::Result<Value> {
    let directory = team.directory(key)?;
    let assignment = Assignment::load(&directory)?;
    let requests = ToolRequestStore::load(&directory)?;

    Ok(json!({
        "collaborator": key,
        "granted": assignment.tools(),
        "requests": requests.context()["requests"],
    }))
}

pub(crate) fn grant_tool(
    team: &Registry,
    key: &str,
    name: &str,
) -> io::Result<Value> {
    validate_registered_tool(name)?;

    let directory = team.directory(key)?;
    let _lock = acquire_tool_lock(&directory)?;
    let mut assignment = Assignment::load(&directory)?;
    let changed = assignment.grant_tool(name)?;

    if changed {
        assignment.save(&directory)?;
    }

    let mut requests = ToolRequestStore::load(&directory)?;
    requests.resolve(&directory, name, "granted")?;

    if let Err(error) = Attention::notify(
        &directory,
        "permission",
        &format!("grant:{name}"),
    ) {
        eprintln!("attention notification failed: {error}");
    }

    Ok(json!({
        "collaborator": key,
        "tool": name,
        "status": if changed { "granted" } else { "already_granted" },
    }))
}

pub(crate) fn revoke_tool(
    team: &Registry,
    key: &str,
    name: &str,
) -> io::Result<Value> {
    validate_registered_tool(name)?;

    let directory = team.directory(key)?;
    let _lock = acquire_tool_lock(&directory)?;
    let mut assignment = Assignment::load(&directory)?;
    let changed = assignment.revoke_tool(name);

    if changed {
        assignment.save(&directory)?;
    }

    let mut requests = ToolRequestStore::load(&directory)?;
    requests.resolve(&directory, name, "revoked")?;

    if let Err(error) = Attention::notify(
        &directory,
        "permission",
        &format!("revoke:{name}"),
    ) {
        eprintln!("attention notification failed: {error}");
    }

    Ok(json!({
        "collaborator": key,
        "tool": name,
        "status": if changed { "revoked" } else { "not_granted" },
    }))
}

pub(crate) fn decline_tool(
    team: &Registry,
    key: &str,
    name: &str,
) -> io::Result<Value> {
    validate_registered_tool(name)?;

    let directory = team.directory(key)?;
    let _lock = acquire_tool_lock(&directory)?;
    let mut requests = ToolRequestStore::load(&directory)?;
    requests.resolve(&directory, name, "declined")?;

    if let Err(error) = Attention::notify(
        &directory,
        "permission",
        &format!("decline:{name}"),
    ) {
        eprintln!("attention notification failed: {error}");
    }

    Ok(json!({
        "collaborator": key,
        "tool": name,
        "status": "declined",
    }))
}

fn validate_registered_tool(name: &str) -> io::Result<()> {
    let name = name.trim();

    if name.is_empty() || name == "finish_session" {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid tool permission",
        ));
    }

    ToolRegistry::new(
        combined_catalog()?,
        &[name.to_string()],
    )?;

    Ok(())
}
fn acquire_tool_lock(directory: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(directory.join("tool-administration.lock"))?;

    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(io::Error::new(
            io::ErrorKind::WouldBlock,
            "Tool administration is already in progress",
        )),
        Err(TryLockError::Error(error)) => Err(error),
    }
}
