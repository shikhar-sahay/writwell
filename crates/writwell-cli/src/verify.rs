use crate::artifacts::{self, Flags};
use std::{ffi::OsString, io, process::ExitCode, str::FromStr};
use writwell_verification::{
    model::{Bounds, MAX_COUNTEREXAMPLE_BYTES, MAX_SCENARIO_BYTES, Model},
    search::{Status, check, reproduce},
};

const HELP: &str = "Writwell bounded authorization verification

  writwell verify scenario --scenario <path> [--json]
  writwell verify check --scenario <path> [--max-depth n] [--max-states n] [--max-transitions n] [--out <counterexample>] [--json]
  writwell verify reproduce --counterexample <path> [--json]

All searches use a finite declarative scenario and never dispatch tools.";

pub(crate) fn run(arguments: Vec<OsString>) -> io::Result<ExitCode> {
    let json = arguments.iter().any(|arg| arg == "--json");
    let Some((command, rest)) = arguments.split_first() else {
        println!("{HELP}");
        return Ok(ExitCode::SUCCESS);
    };
    let accepted: &[&str] = match command.to_str() {
        Some("--help" | "-h") if rest.is_empty() => {
            println!("{HELP}");
            return Ok(ExitCode::SUCCESS);
        }
        Some("scenario") => &["--scenario"],
        Some("check") => &[
            "--scenario",
            "--max-depth",
            "--max-states",
            "--max-transitions",
            "--out",
        ],
        Some("reproduce") => &["--counterexample"],
        _ => return artifacts::failure(json, 2, "usage_error", HELP),
    };
    let flags = match Flags::parse(rest, accepted) {
        Ok(flags) => flags,
        Err(error) => return artifacts::failure(json, 2, "usage_error", &error),
    };
    if command == "reproduce" {
        let result = flags
            .path("--counterexample")
            .and_then(|path| artifacts::read(path, MAX_COUNTEREXAMPLE_BYTES))
            .and_then(|bytes| reproduce(&bytes));
        return match result {
            Ok(artifact) => {
                if json {
                    artifacts::print(&artifact)?;
                } else {
                    println!(
                        "Reproduced {} in {} transitions",
                        artifact.identity,
                        artifact.trace.steps.len()
                    );
                }
                Ok(ExitCode::SUCCESS)
            }
            Err(error) => artifacts::failure(json, 3, "invalid_counterexample", &error),
        };
    }
    let model = match flags
        .path("--scenario")
        .and_then(|path| artifacts::read(path, MAX_SCENARIO_BYTES))
        .and_then(|bytes| Model::parse(&bytes))
    {
        Ok(model) => model,
        Err(error) => return artifacts::failure(json, 3, "invalid_scenario", &error),
    };
    if command == "scenario" {
        artifacts::print(&serde_json::json!({
            "status": "valid_scenario", "identity": model.identity(),
            "contract": model.contract_digest(), "bounds": model.bounds(),
        }))?;
        return Ok(ExitCode::SUCCESS);
    }
    let run = || -> Result<_, String> {
        let declared = model.bounds();
        let effective = Bounds {
            depth: bound(&flags, "--max-depth", declared.depth)?,
            states: bound(&flags, "--max-states", declared.states)?,
            transitions: bound(&flags, "--max-transitions", declared.transitions)?,
        };
        let report = check(&model, effective)?;
        if let (Some(path), Some(artifact)) = (flags.optional_path("--out"), &report.counterexample)
        {
            artifacts::write(path, artifact)?;
        }
        Ok(report)
    };
    match run() {
        Ok(report) => {
            if json {
                artifacts::print(&report)?;
            } else {
                println!(
                    "{:?}, {} expanded states and {} action attempts",
                    report.status, report.explored_states, report.explored_transitions
                );
                if let Some(counterexample) = &report.counterexample {
                    println!(
                        "{:?} violated at depth {} ({})",
                        counterexample.trace.invariant,
                        counterexample.trace.steps.len(),
                        counterexample.identity
                    );
                }
                println!("{}", report.limitations);
            }
            Ok(match report.status {
                Status::CounterexampleFound => ExitCode::from(5),
                Status::InconclusiveResourceLimit => ExitCode::from(4),
                _ => ExitCode::SUCCESS,
            })
        }
        Err(error) => artifacts::failure(json, 3, "verification_failed", &error),
    }
}

fn bound<T: FromStr>(flags: &Flags<'_>, name: &str, default: T) -> Result<T, String> {
    match flags.optional_path(name) {
        None => Ok(default),
        Some(value) => value
            .to_str()
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| format!("invalid {name}")),
    }
}
