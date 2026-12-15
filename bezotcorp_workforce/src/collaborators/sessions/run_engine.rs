use std::io;
use std::path::Path;

use serde_json::{Value, json};

use bezotcorp_site_common::today_yyyy_mm_dd;

use crate::collaborators::assignment::Assignment;
use crate::collaborators::decisions::decide;
use crate::collaborators::resources::{
    ResourcePolicy, SessionBudget,
};
use crate::collaborators::sessions::environment::Environment;
use crate::tools::ToolRegistry;

const MAXIMUM_RECENT_RESULTS: usize = 6;
const MAXIMUM_HISTORY_BYTES: usize = 8 * 1024;
const MAXIMUM_ERROR_BYTES: usize = 2 * 1024;

pub(crate) fn run_engine(
    model: &str,
    persona: &str,
    directory: &Path,
    catalog: &Value,
    environment: &mut impl Environment,
) -> io::Result<()> {
    let policy = ResourcePolicy::default();
    let budget = SessionBudget::new(&policy);
    let mut recent_results: Vec<Value> = Vec::new();

    for _ in 0..32 {
        if budget.is_exhausted() {
            break;
        }

        let (assignment, registry) =
            current_registry(directory, catalog)?;

        let available_actions = registry.descriptions();

        let context = json!({
            "date": today_yyyy_mm_dd(),
            "organization": assignment.organization(),
            "role": assignment.role(),
            "remaining_seconds": budget.remaining().as_secs(),
            "workspace": environment.context()?,
            "recent_results": recent_results,
        });

        let decision = decide(
            model,
            persona,
            &context,
            &available_actions,
        )?;

        let (_, action) = decision.into_parts();

        if budget.is_exhausted() {
            break;
        }

        // Permissions may have changed while inference was running.
        // Never authorize from the registry used to build the prompt.
        let (_, registry) =
            current_registry(directory, catalog)?;

        let result = match registry.authorize(&action) {
            Ok("finish_session") => {
                environment.finish(model, persona)?;
                return Ok(());
            }

            Ok(name) => {
                let name = name.to_string();

                match environment.execute(action) {
                    Ok(value) => json!({
                        "action": name,
                        "success": true,
                        "result": value,
                    }),

                    Err(error) => json!({
                        "action": name,
                        "success": false,
                        "error": compact_error(&error.to_string()),
                    }),
                }
            }

            Err(error) => json!({
                "success": false,
                "error": compact_error(&error.to_string()),
            }),
        };

        if let Err(error) = environment.observe(&result) {
            eprintln!("memory observation failed: {error}");
        }

        remember(&mut recent_results, result)?;
    }

    environment.finish(model, persona)
}

fn current_registry(
    directory: &Path,
    catalog: &Value,
) -> io::Result<(Assignment, ToolRegistry)> {
    let assignment = Assignment::load(directory)?;

    let definitions = catalog.as_array().ok_or_else(|| {
        io::Error::other("Invalid tool catalog")
    })?;

    let grants = assignment
        .tools()
        .iter()
        .filter(|name| {
            definitions.iter().any(|definition| {
                definition["type"].as_str()
                    == Some(name.as_str())
            })
        })
        .cloned()
        .collect::<Vec<_>>();

    let registry = ToolRegistry::new(
        catalog.clone(),
        &grants,
    )?;

    Ok((assignment, registry))
}

fn remember(
    history: &mut Vec<Value>,
    mut result: Value,
) -> io::Result<()> {
    let bytes = serde_json::to_vec(&result)
        .map_err(io::Error::other)?;

    if bytes.len() + 2 > MAXIMUM_HISTORY_BYTES {
        result = json!({
            "action": result.get("action"),
            "success": result.get("success"),
            "truncated": true,
            "original_bytes": bytes.len(),
        });
    }

    history.push(result);

    while history.len() > MAXIMUM_RECENT_RESULTS
        || serde_json::to_vec(&history)
            .map_err(io::Error::other)?
            .len() > MAXIMUM_HISTORY_BYTES
    {
        history.remove(0);
    }

    Ok(())
}

fn compact_error(message: &str) -> String {
    if message.len() <= MAXIMUM_ERROR_BYTES {
        return message.to_string();
    }

    let mut diagnostics = String::new();

    for line in message.lines() {
        let normalized = line.trim().to_ascii_lowercase();

        if normalized.contains("error")
            || normalized.contains("erreur")
            || normalized.contains("failed")
            || normalized.contains("fatal")
            || normalized.contains("panicked")
            || normalized.starts_with("-->")
        {
            diagnostics.push_str(line.trim());
            diagnostics.push('\n');

            if diagnostics.len() >= MAXIMUM_ERROR_BYTES {
                break;
            }
        }
    }

    if diagnostics.is_empty() {
        let mut start = message.len()
            .saturating_sub(MAXIMUM_ERROR_BYTES);

        while !message.is_char_boundary(start) {
            start += 1;
        }

        return message[start..].to_string();
    }

    let mut end = diagnostics.len().min(MAXIMUM_ERROR_BYTES);

    while !diagnostics.is_char_boundary(end) {
        end -= 1;
    }

    diagnostics.truncate(end);

    diagnostics
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::collaborators::sessions::run_engine::{
        MAXIMUM_ERROR_BYTES, MAXIMUM_HISTORY_BYTES,
        compact_error, remember,
    };

    #[test]
    fn keeps_relevant_diagnostics_from_large_outputs() {
        let output = format!(
            "{}\nerror[E0308]: mismatched types\n{}",
            "test example ... ok\n".repeat(1000),
            "test example ... ok\n".repeat(1000),
        );

        let result = compact_error(&output);

        assert!(result.contains("E0308"));
        assert!(!result.contains("test example"));
        assert!(result.len() <= MAXIMUM_ERROR_BYTES);
    }

    #[test]
    fn history_has_a_global_size_limit() {
        let mut history = Vec::new();

        for index in 0..20 {
            remember(
                &mut history,
                json!({
                    "index": index,
                    "result": "a".repeat(3000),
                }),
            ).unwrap();
        }

        assert!(
            serde_json::to_vec(&history).unwrap().len()
                <= MAXIMUM_HISTORY_BYTES
        );

        assert_eq!(history.last().unwrap()["index"], 19);
    }

    #[test]
    fn preserves_unicode_boundaries() {
        let result = compact_error(&"é".repeat(5000));

        assert!(result.len() <= MAXIMUM_ERROR_BYTES);
    }
}
