use crate::artifacts;
use serde_json::{Value, json};
use std::path::Path;
use writwell_runtime::{
    OperatorCommand,
    config::Config,
    operator_call, policy_record,
    registry::{Change, Digest, Registry, ServerStatus},
};

pub(crate) async fn run(
    config: &Config,
    credential: Option<&Path>,
    args: &[&str],
) -> Result<Value, String> {
    let call = |command| operator_call(config, credential, command);
    let invalid = || "invalid registry command; see operator --help".to_owned();
    let revision = |text: &str| text.parse::<u64>().map_err(|_| invalid());
    let digest = |text: &str| text.parse::<Digest>().map_err(|_| invalid());
    let load = |file: &str| Config::load(Path::new(file)).map_err(|error| error.to_string());
    let (expected, change, source) = match args {
        ["inspect"] => return call(OperatorCommand::ManagementState).await,
        ["profile"] => return Ok(json!(config.management_profile()?)),
        ["server", "inspect", selected] => {
            return call(OperatorCommand::ManagementServer {
                digest: digest(selected)?,
            })
            .await;
        }
        ["policy", "inspect", selected] => {
            return call(OperatorCommand::ManagementPolicy {
                digest: digest(selected)?,
            })
            .await;
        }
        ["policy", "compare", first, second] => {
            return call(OperatorCommand::ManagementCompare {
                before: digest(first)?,
                after: digest(second)?,
            })
            .await;
        }
        ["snapshot", "preview", file] => {
            return call(OperatorCommand::ManagementPreview {
                snapshot: load(file)?.management_profile()?,
            })
            .await;
        }
        [
            "server",
            action @ ("admit" | "validate"),
            server,
            expected,
            remaining @ ..,
        ] => {
            let loaded = match remaining {
                [] => None,
                [file] => Some(load(file)?),
                _ => return Err(invalid()),
            };
            let candidate = loaded.as_ref().unwrap_or(config);
            let id = server.parse().map_err(|_| invalid())?;
            let record = candidate.server_revision(&id)?;
            let selected = record.digest().map_err(|error| error.to_string())?;
            let expected = revision(expected)?;
            if *action == "admit" {
                candidate.verify_server_identity(&id)?;
                return call(OperatorCommand::ManagementMutation {
                    revision: expected,
                    change: Box::new(Change::AdmitServer { record }),
                    source: None,
                })
                .await;
            }
            let state = call(OperatorCommand::ManagementState).await?;
            let state: Registry =
                serde_json::from_value(state["registry"].clone()).map_err(|_| invalid())?;
            if state.revision != expected
                || state
                    .server_revisions
                    .get(&selected)
                    .is_none_or(|row| row.record != record)
            {
                return Err("server revision must be admitted and current before discovery".into());
            }
            let report = candidate.validate_server(&id).await?;
            if !report.valid() {
                return Err(format!(
                    "catalog validation failed: {}",
                    serde_json::to_string(&report).map_err(|_| invalid())?
                ));
            }
            let committed = call(OperatorCommand::ManagementMutation {
                revision: expected,
                change: Box::new(Change::ValidateServer { digest: selected }),
                source: None,
            })
            .await?;
            return Ok(json!({"catalog":report,"revision":committed["revision"]}));
        }
        ["server", "state", server, state, expected] => {
            let status = match *state {
                "enabled" => ServerStatus::Enabled,
                "disabled" => ServerStatus::Disabled,
                "retired" => ServerStatus::Retired,
                _ => return Err(invalid()),
            };
            (
                revision(expected)?,
                Change::SetServer {
                    server: server.parse().map_err(|_| invalid())?,
                    status,
                },
                None,
            )
        }
        ["policy", "add", file, expected] => {
            let bytes = artifacts::read(Path::new(file), 12_000)?;
            let contract = writwell_contract::compile(&bytes).map_err(|error| error.to_string())?;
            let source = String::from_utf8(bytes).map_err(|_| "invalid policy encoding")?;
            (
                revision(expected)?,
                Change::AddPolicy {
                    record: policy_record(&contract).map_err(|error| error.to_string())?,
                },
                Some(source),
            )
        }
        [
            "policy",
            action @ ("validate" | "retire"),
            selected,
            expected,
        ] => {
            let digest = digest(selected)?;
            let change = if *action == "validate" {
                Change::ValidatePolicy { digest }
            } else {
                Change::RetirePolicy { digest }
            };
            (revision(expected)?, change, None)
        }
        ["snapshot", "create", file, expected] => (
            revision(expected)?,
            Change::CreateSnapshot {
                snapshot: load(file)?.management_profile()?,
            },
            None,
        ),
        [
            "snapshot",
            action @ ("activate" | "rollback" | "bind"),
            selected,
            expected,
        ] => {
            let digest = digest(selected)?;
            let change = if *action == "bind" {
                Change::Bind { digest }
            } else {
                Change::Activate {
                    digest,
                    rollback: *action == "rollback",
                }
            };
            (revision(expected)?, change, None)
        }
        _ => return Err(invalid()),
    };
    call(OperatorCommand::ManagementMutation {
        revision: expected,
        change: Box::new(change),
        source,
    })
    .await
}
