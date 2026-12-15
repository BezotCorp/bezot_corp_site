use std::io;

use serde_json::Value;

use crate::tools::{
    communication_catalog, editorial_catalog,
    personal_catalog, web_catalog,
};

pub(crate) fn combined_catalog() -> io::Result<Value> {
    let mut definitions = Vec::new();

    for catalog in [
        editorial_catalog(),
        personal_catalog(),
        communication_catalog(),
        web_catalog(),
    ] {
        let entries = catalog.as_array().ok_or_else(|| {
            io::Error::other("Invalid tool catalog")
        })?;

        definitions.extend(entries.iter().cloned());
    }

    Ok(Value::Array(definitions))
}

pub(crate) fn available_tool_names() -> io::Result<Vec<String>> {
    let catalog = combined_catalog()?;
    let entries = catalog.as_array().ok_or_else(|| {
        io::Error::other("Invalid tool catalog")
    })?;

    let mut names = entries
        .iter()
        .filter_map(|entry| entry["type"].as_str())
        .map(str::to_string)
        .collect::<Vec<_>>();

    names.sort();
    names.dedup();

    Ok(names)
}
