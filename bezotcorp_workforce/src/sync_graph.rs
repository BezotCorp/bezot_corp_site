use std::io;

use serde_json::Value;

use crate::cli_options::CliOptions;
use crate::collaborators::{ContractRegistry, TaskBoard};
use crate::typedb_connection::Connection;

pub(crate) fn run(options: &CliOptions) -> io::Result<()> {
        let registry = options.registry()?;
        let organizations = registry.list()?;
        let organizations = organizations["organizations"]
            .as_array()
            .ok_or_else(|| io::Error::other("Invalid organization registry"))?
            .clone();

        let collaborators = registry.list()?;
        let collaborators = collaborators["collaborators"]
            .as_array()
            .ok_or_else(|| io::Error::other("Invalid collaborator registry"))?
            .clone();

        let contract_sources = collaborators
            .iter()
            .map(|collaborator| {
                let key = collaborator["key"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("Invalid collaborator key"))?;
                let id = collaborator["id"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("Invalid collaborator identifier"))?;
                let contracts = ContractRegistry::all(
                    &registry.directory(key)?,
                )?;

                Ok::<_, io::Error>((id.to_owned(), contracts))
            })
            .collect::<io::Result<Vec<_>>>()?;

        let runtime = tokio::runtime::Runtime::new().map_err(io::Error::other)?;

        runtime.block_on(async {
            let connection = Connection::from_environment()
                .await
                .map_err(|error| io::Error::other(error.to_string()))?;

            let existing_tasks = connection
                .read_tasks()
                .await
                .map_err(|error| io::Error::other(error.to_string()))?;

            let existing_tasks = existing_tasks
                .into_iter()
                .filter_map(|value| serde_json::from_str::<Value>(&value).ok())
                .filter_map(|value| value["graph-id"].as_str().map(str::to_owned))
                .collect::<std::collections::BTreeSet<_>>();

            let collaborators_by_key = collaborators
                .iter()
                .filter_map(|collaborator| {
                    Some((
                        collaborator["key"].as_str()?.to_owned(),
                        collaborator["id"].as_str()?.to_owned(),
                    ))
                })
                .collect::<std::collections::BTreeMap<_, _>>();

            for collaborator in collaborators {
                let key = collaborator["key"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("Invalid collaborator key"))?;
                let tasks = TaskBoard::load(&registry.directory(key)?)?.all();

                for task in tasks {
                    let id = task["id"]
                        .as_str()
                        .ok_or_else(|| io::Error::other("Invalid task identifier"))?;

                    if existing_tasks.contains(id) {
                        continue;
                    }

                    let sender_id = collaborators_by_key
                        .get(task["sender"].as_str().unwrap_or_default())
                        .ok_or_else(|| io::Error::other("Unknown task sender"))?;
                    let recipient_id = collaborators_by_key
                        .get(task["recipient"].as_str().unwrap_or_default())
                        .ok_or_else(|| io::Error::other("Unknown task recipient"))?;
                    let created_at = task["created"]
                        .as_str()
                        .ok_or_else(|| io::Error::other("Invalid task creation date"))?;

                    connection
                        .create_task(
                            id,
                            sender_id,
                            recipient_id,
                            task["subject"].as_str().unwrap_or_default(),
                            task["content"].as_str().unwrap_or_default(),
                            &format!("{created_at}T00:00:00Z"),
                        )
                        .await
                        .map_err(|error| io::Error::other(error.to_string()))?;

                    let status = task["status"].as_str().unwrap_or("pending");
                    if status != "pending" {
                        connection
                            .update_task(
                                id,
                                status,
                                task["report"].as_str().unwrap_or_default(),
                                task["updated"]
                                    .as_str()
                                    .unwrap_or(created_at),
                            )
                            .await
                            .map_err(|error| io::Error::other(error.to_string()))?;
                    }
                }
            }

            let existing_contracts = connection
                .read_contracts()
                .await
                .map_err(|error| io::Error::other(error.to_string()))?;

            let existing_contracts = existing_contracts
                .into_iter()
                .filter_map(|value| serde_json::from_str::<Value>(&value).ok())
                .filter_map(|value| {
                    value["graph-id"]
                        .as_str()
                        .map(str::to_owned)
                })
                .collect::<std::collections::BTreeSet<_>>();

            for (collaborator_id, contracts) in &contract_sources {
                let contracts = contracts
                    .as_array()
                    .ok_or_else(|| io::Error::other("Invalid contract registry"))?;

                for contract in contracts {
                    let id = contract["id"]
                        .as_str()
                        .ok_or_else(|| io::Error::other("Invalid contract identifier"))?;

                    if existing_contracts.contains(id) {
                        continue;
                    }

                    let organization_id = contract["organization_id"]
                        .as_str()
                        .ok_or_else(|| io::Error::other("Invalid contract organization"))?;
                    let starts_at = contract["starts_at"]
                        .as_str()
                        .ok_or_else(|| io::Error::other("Invalid contract start date"))?;
                    let ends_at = contract["ends_at"].as_str();
                    let terms = contract["terms"]
                        .as_str()
                        .ok_or_else(|| io::Error::other("Invalid contract terms"))?;
                    let created_at = contract["events"]
                        .as_array()
                        .and_then(|events| events.first())
                        .and_then(|event| event["date"].as_str())
                        .ok_or_else(|| io::Error::other("Invalid contract creation date"))?;

                    connection
                        .create_contract(
                            id,
                            organization_id,
                            collaborator_id,
                            starts_at,
                            ends_at,
                            terms,
                            created_at,
                        )
                        .await
                        .map_err(|error| io::Error::other(error.to_string()))?;

                    if let Some(events) = contract["events"].as_array() {
                        for (sequence, event) in events.iter().enumerate() {
                            let status = event["status"]
                                .as_str()
                                .ok_or_else(|| io::Error::other("Invalid contract decision status"))?;
                            let date = event["date"]
                                .as_str()
                                .ok_or_else(|| io::Error::other("Invalid contract decision date"))?;
                            let reason = event["reason"]
                                .as_str()
                                .ok_or_else(|| io::Error::other("Invalid contract decision reason"))?;

                            connection
                                .record_contract_decision(
                                    &format!("{id}:decision:{sequence}"),
                                    id,
                                    date,
                                    sequence as i64,
                                    status,
                                    reason,
                                )
                                .await
                                .map_err(|error| io::Error::other(error.to_string()))?;
                        }
                    }

                    if let Some(assignments) = contract["assignments"].as_array() {
                        for assignment in assignments {
                            let target = &assignment["target"];
                            let target_type = target["kind"]
                                .as_str()
                                .ok_or_else(|| io::Error::other("Invalid contract assignment target"))?;
                            let target_id = target["value"]
                                .as_str()
                                .ok_or_else(|| io::Error::other("Invalid contract assignment identifier"))?;
                            let starts_at = assignment["starts_at"]
                                .as_str()
                                .ok_or_else(|| io::Error::other("Invalid assignment start date"))?;
                            let attributed_at = assignment["attributed_at"]
                                .as_str()
                                .ok_or_else(|| io::Error::other("Invalid assignment attribution date"))?;

                            connection
                                .assign_contract_target(
                                    assignment["id"]
                                        .as_str()
                                        .ok_or_else(|| io::Error::other("Invalid assignment identifier"))?,
                                    id,
                                    target_type,
                                    target_id,
                                    starts_at,
                                    assignment["ends_at"].as_str(),
                                    attributed_at,
                                )
                                .await
                                .map_err(|error| io::Error::other(error.to_string()))?;
                        }
                    }
                }
            }

            let existing = connection
                .read_organizations()
                .await
                .map_err(|error| io::Error::other(error.to_string()))?;

            let existing = existing
                .into_iter()
                .filter_map(|value| serde_json::from_str::<Value>(&value).ok())
                .filter_map(|value| {
                    Some((
                        value["graph-id"].as_str()?.to_owned(),
                        value["display-name"].as_str()?.to_owned(),
                    ))
                })
                .collect::<std::collections::BTreeMap<_, _>>();

            let collaborators = options.registry()?.list()?;
            let collaborators = collaborators["collaborators"]
                .as_array()
                .ok_or_else(|| io::Error::other("Invalid collaborator registry"))?;

            let existing_collaborators = connection
                .read_collaborators()
                .await
                .map_err(|error| io::Error::other(error.to_string()))?;

            let existing_collaborators = existing_collaborators
                .into_iter()
                .filter_map(|value| serde_json::from_str::<Value>(&value).ok())
                .filter_map(|value| {
                    Some((
                        value["graph-id"].as_str()?.to_owned(),
                        value["collaborator-kind"].as_str()?.to_owned(),
                    ))
                })
                .collect::<std::collections::BTreeMap<_, _>>();

            for collaborator in collaborators {
                let id = collaborator["id"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("Invalid collaborator identifier"))?;
                let kind = collaborator["kind"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("Invalid collaborator kind"))?;

                if !existing_collaborators.contains_key(id) {
                    connection
                        .create_collaborator(id, kind, &bezotcorp_site_common::today_yyyy_mm_dd())
                        .await
                        .map_err(|error| io::Error::other(error.to_string()))?;
                }
            }

            for organization in organizations {
                let id = organization["id"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("Invalid organization identifier"))?;
                let name = organization["name"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("Invalid organization name"))?;
                let created_at = organization["created_at"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("Invalid organization date"))?;

                match existing.get(id) {
                    Some(previous) if previous != name => {
                        connection
                            .rename_organization(id, name)
                            .await
                            .map_err(|error| io::Error::other(error.to_string()))?;
                    }

                    Some(_) => {}

                    None => {
                        connection
                            .create_organization(id, name, created_at)
                            .await
                            .map_err(|error| io::Error::other(error.to_string()))?;
                    }
                }
            }

            Ok::<_, io::Error>(())
        })?;

        println!("Workforce organizations and collaborators synchronized");
        Ok(())
    }

