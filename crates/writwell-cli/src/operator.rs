use std::{
    ffi::OsString,
    io::{self, BufRead, Read, Write},
    path::Path,
    process::ExitCode,
};
use writwell_core::RequestId;
use writwell_runtime::{
    Capture, Entries, OperatorCommand, ReviewAction, WorkflowAction, config::Config,
    initialize_operator, operator_call,
};

const HELP: &str = "Writwell local operator commands

  writwell storage init|migrate --config <path> [--capture-replay]
  writwell storage provision --config <new> --from <existing> [--capture-replay]
  writwell storage deployment preview|activate|rollback --config <base> --current <current> --candidate <proposed> --revision <revision> [--confirm]
  writwell operator --config <path> registry inspect|profile
  writwell operator --config <path> registry server admit|validate <id> <revision> [trusted-config]
  writwell operator --config <path> registry server inspect <digest>
  writwell operator --config <path> registry server state <id> enabled|disabled|retired <revision>
  writwell operator --config <path> registry policy add <source> <revision>
  writwell operator --config <path> registry policy validate|retire <digest> <revision>
  writwell operator --config <path> registry policy inspect <digest>
  writwell operator --config <path> registry policy compare <before> <after>
  writwell operator --config <path> registry snapshot preview <trusted-config>
  writwell operator --config <path> registry snapshot create <trusted-config> <revision>
  writwell operator --config <path> registry snapshot activate|rollback|bind <digest> <revision>
  writwell operator --config <path> contexts list
  writwell operator --config <path> contexts create-session <id> <snapshot> <budget> <expires-unix> <revision> <credential-file>
  writwell operator --config <path> contexts open-login <principal> <expires-unix> <revision> <credential-file>
  writwell operator --config <path> contexts apply <revision> <change.json> --confirm
  writwell operator --config <path> init|rotate|status
  writwell operator --config <path> sessions inspect|terminate
  writwell operator --config <path> workflows inspect
  writwell operator --config <path> workflows create|activate|pause|resume <id> <revision>
  writwell operator --config <path> workflows terminate <id> <revision> --confirm-termination
  writwell operator --config <path> approvals list [offset]
  writwell operator --config <path> approvals show|approve|deny|revoke <id>
  writwell operator --config <path> executions list [offset]
  writwell operator --config <path> executions show <id>

Use --credential-file <path> after the configuration path to select a private credential file for online commands.
Approval requires typing APPROVE followed by the challenge ID after reviewing the request.";

pub(crate) fn storage(args: Vec<OsString>) -> io::Result<ExitCode> {
    if help(&args) {
        return help_output();
    }
    if args.first().is_some_and(|arg| arg == "deployment") {
        return deployment(&args[1..]);
    }
    let invalid = || Err("expected storage init|migrate --config <path> [--capture-replay]".into());
    let [command, flag, path, rest @ ..] = args.as_slice() else {
        return report(invalid(), 2);
    };
    if command == "provision" && flag == "--config" {
        let [from, prior, capture @ ..] = rest else {
            return report(invalid(), 2);
        };
        if from != "--from" {
            return report(invalid(), 2);
        }
        let Some(capture) = capture_flag(capture) else {
            return report(invalid(), 2);
        };
        let result = (|| {
            let source = Config::load(Path::new(prior)).map_err(|error| error.to_string())?;
            let target = Config::load(Path::new(path)).map_err(|error| error.to_string())?;
            target.provision_from(&source, capture)
        })();
        return report(result, 3);
    }
    if (command != "init" && command != "migrate") || flag != "--config" {
        return report(invalid(), 2);
    }
    let Some(capture) = capture_flag(rest) else {
        return report(invalid(), 2);
    };
    let result = Config::load(Path::new(path))
        .map_err(|error| error.to_string())
        .and_then(|config| config.initialize_storage(capture, command == "migrate"));
    report(result, 3)
}

fn deployment(args: &[OsString]) -> io::Result<ExitCode> {
    use writwell_runtime::Maintenance;
    let invalid = || {
        report(
            Err("invalid deployment maintenance arguments. See storage --help".into()),
            2,
        )
    };
    let [
        mode,
        base_flag,
        base,
        current_flag,
        current,
        candidate_flag,
        candidate,
        revision_flag,
        revision,
        confirm @ ..,
    ] = args
    else {
        return invalid();
    };
    if base_flag != "--config"
        || current_flag != "--current"
        || candidate_flag != "--candidate"
        || revision_flag != "--revision"
    {
        return invalid();
    }
    let mode = match (mode.to_str(), confirm) {
        (Some("preview"), []) => Maintenance::Preview,
        (Some("activate"), [flag]) if flag == "--confirm" => Maintenance::Activate,
        (Some("rollback"), [flag]) if flag == "--confirm" => Maintenance::Rollback,
        _ => return invalid(),
    };
    let Some(revision) = revision.to_str().and_then(|value| value.parse().ok()) else {
        return invalid();
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let load = |path: &OsString| Config::load(Path::new(path)).map_err(|error| error.to_string());
    let result = runtime.block_on(async {
        load(base)?
            .maintain_deployment(&load(current)?, &load(candidate)?, revision, mode)
            .await
    });
    report(result, 3)
}

fn capture_flag(args: &[OsString]) -> Option<Capture> {
    match args {
        [] => Some(Capture::EvidenceOnly),
        [flag] if flag == "--capture-replay" => Some(Capture::AuthorizationMetadata),
        _ => None,
    }
}

pub(crate) fn operator(args: Vec<OsString>) -> io::Result<ExitCode> {
    if help(&args) {
        return help_output();
    }
    let [flag, path, rest @ ..] = args.as_slice() else {
        return report(Err("expected operator --config <path> <command>".into()), 2);
    };
    if flag != "--config" {
        return report(Err("expected operator --config <path> <command>".into()), 2);
    }
    let config = match Config::load(Path::new(path)) {
        Ok(config) => config,
        Err(error) => return report(Err(error.to_string()), 3),
    };
    let (credential, rest) = match rest {
        [flag, location, rest @ ..] if flag == "--credential-file" => {
            (Some(Path::new(location)), rest)
        }
        _ => (None, rest),
    };
    let text: Option<Vec<_>> = rest.iter().map(|value| value.to_str()).collect();
    let Some(text) = text else {
        return report(Err("invalid operator command".into()), 2);
    };
    if let [command @ ("init" | "rotate")] = text.as_slice() {
        if credential.is_some() {
            return report(
                Err("initialization and rotation use the configured credential path".into()),
                2,
            );
        }
        return report(initialize_operator(&config, *command == "rotate"), 3);
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    if let ["registry", command @ ..] = text.as_slice() {
        return report(
            runtime.block_on(crate::management::run(&config, credential, command)),
            1,
        );
    }
    if let ["contexts", command @ ..] = text.as_slice() {
        return report(runtime.block_on(contexts(&config, credential, command)), 1);
    }
    let result = match parse(&text) {
        Ok(Invocation::Command(command)) => {
            runtime.block_on(operator_call(&config, credential, command))
        }
        Ok(Invocation::Review(id, action)) => review(&runtime, &config, credential, id, action)?,
        Err(error) => return report(Err(error), 2),
    };
    report(result, 1)
}

async fn contexts(
    config: &Config,
    credential: Option<&Path>,
    args: &[&str],
) -> Result<serde_json::Value, String> {
    let invalid = || "invalid context command; see operator --help".to_owned();
    let revision = |value: &str| value.parse::<u64>().map_err(|_| invalid());
    let time = |value: &str| revision(value).map(writwell_core::Timestamp);
    let command = match args {
        ["list"] => OperatorCommand::ContextView,
        ["apply", expected, path, "--confirm"] => {
            let bytes = crate::artifacts::read(Path::new(path), 16_384)?;
            let change = serde_json::from_value(
                writwell_runtime::strict_operator_json(&bytes).map_err(|_| invalid())?,
            )
            .map_err(|_| invalid())?;
            OperatorCommand::ContextChange {
                revision: revision(expected)?,
                change: Box::new(change),
            }
        }
        [
            "create-session",
            id,
            snapshot,
            budget,
            expires,
            expected,
            output,
        ] => {
            return writwell_runtime::provision_context_credential(
                config,
                credential,
                Path::new(output),
                revision(expected)?,
                writwell_runtime::ContextEnrollment {
                    id: id.parse().map_err(|_| invalid())?,
                    snapshot: snapshot.parse().map_err(|_| invalid())?,
                    budget: budget.parse().map_err(|_| invalid())?,
                    expires_at: time(expires)?,
                },
            )
            .await;
        }
        ["open-login", id, expires, expected, output] => {
            return writwell_runtime::provision_scoped_login(
                config,
                credential,
                Path::new(output),
                revision(expected)?,
                id.parse().map_err(|_| invalid())?,
                time(expires)?,
            )
            .await;
        }
        _ => return Err(invalid()),
    };
    operator_call(config, credential, command).await
}

enum Invocation {
    Command(OperatorCommand),
    Review(RequestId, ReviewAction),
}

fn parse(args: &[&str]) -> Result<Invocation, String> {
    let invalid = || "invalid operator command; see operator --help".to_owned();
    let command = match args {
        ["status"] | ["sessions" | "workflows", "inspect"] => OperatorCommand::Status,
        [
            "workflows",
            action @ ("create" | "activate" | "pause" | "resume"),
            id,
            revision,
        ] => {
            let action = match *action {
                "create" => WorkflowAction::Create,
                "activate" => WorkflowAction::Activate,
                "pause" => WorkflowAction::Pause,
                _ => WorkflowAction::Resume,
            };
            OperatorCommand::WorkflowTransition {
                id: id.parse().map_err(|_| invalid())?,
                revision: revision.parse().map_err(|_| invalid())?,
                action,
            }
        }
        [
            "workflows",
            "terminate",
            id,
            revision,
            "--confirm-termination",
        ] => OperatorCommand::WorkflowTransition {
            id: id.parse().map_err(|_| invalid())?,
            revision: revision.parse().map_err(|_| invalid())?,
            action: WorkflowAction::Terminate,
        },
        ["sessions", "terminate"] => OperatorCommand::Terminate,
        [kind @ ("approvals" | "executions"), "list", rest @ ..] => {
            let offset = match rest {
                [] => 0,
                [offset] => offset.parse().map_err(|_| invalid())?,
                _ => return Err(invalid()),
            };
            OperatorCommand::List {
                entries: entries(kind),
                offset,
            }
        }
        [kind @ ("approvals" | "executions"), "show", id] => OperatorCommand::Show {
            entries: entries(kind),
            id: id.parse().map_err(|_| invalid())?,
        },
        ["approvals", action @ ("approve" | "deny" | "revoke"), id] => {
            let action = match *action {
                "approve" => ReviewAction::Approve,
                "deny" => ReviewAction::Deny,
                _ => ReviewAction::Revoke,
            };
            return Ok(Invocation::Review(
                id.parse().map_err(|_| invalid())?,
                action,
            ));
        }
        _ => return Err(invalid()),
    };
    Ok(Invocation::Command(command))
}

fn entries(kind: &str) -> Entries {
    if kind == "approvals" {
        Entries::Approvals
    } else {
        Entries::Executions
    }
}

fn review(
    runtime: &tokio::runtime::Runtime,
    config: &Config,
    credential: Option<&Path>,
    id: RequestId,
    action: ReviewAction,
) -> io::Result<Result<serde_json::Value, String>> {
    let command = OperatorCommand::Show {
        entries: Entries::Approvals,
        id: id.clone(),
    };
    let details = match runtime.block_on(operator_call(config, credential, command)) {
        Ok(details) => details,
        Err(error) => return Ok(Err(error)),
    };
    let Some(digest) = details["digest"].as_str() else {
        return Ok(Err("missing exact review digest".into()));
    };
    if matches!(action, ReviewAction::Approve) {
        {
            let mut stderr = io::stderr().lock();
            serde_json::to_writer_pretty(&mut stderr, &details).map_err(io::Error::other)?;
            writeln!(
                stderr,
                "\nApproval authorizes one real upstream action for this exact request."
            )?;
            writeln!(stderr, "Type APPROVE {id} to confirm.")?;
            stderr.flush()?;
        }
        let mut line = String::new();
        io::stdin().lock().take(256).read_line(&mut line)?;
        if line.trim_end_matches(['\n', '\r']) != format!("APPROVE {id}") {
            return Ok(Err("approval confirmation did not match".into()));
        }
    }
    Ok(runtime.block_on(operator_call(
        config,
        credential,
        OperatorCommand::Review {
            id,
            digest: digest.to_owned(),
            action,
        },
    )))
}

fn help(args: &[OsString]) -> bool {
    args.len() == 1 && (args[0] == "--help" || args[0] == "-h")
}

fn help_output() -> io::Result<ExitCode> {
    writeln!(io::stdout().lock(), "{HELP}")?;
    Ok(ExitCode::SUCCESS)
}

fn report(result: Result<serde_json::Value, String>, code: u8) -> io::Result<ExitCode> {
    match result {
        Ok(value) => {
            let mut out = io::stdout().lock();
            serde_json::to_writer_pretty(&mut out, &value).map_err(io::Error::other)?;
            writeln!(out)?;
            Ok(ExitCode::SUCCESS)
        }
        Err(error) => {
            writeln!(io::stderr().lock(), "writwell: {error}")?;
            Ok(ExitCode::from(code))
        }
    }
}
