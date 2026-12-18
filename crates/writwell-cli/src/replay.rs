use crate::{
    artifacts::{self, Flags},
    evidence,
};
use std::{ffi::OsString, io, process::ExitCode};
use writwell_contract::{MAX_CONTRACT_BYTES, compile};
use writwell_verification::replay::{Mode, Status, analyze, analyze_context_baseline};

const MAX_POLICY_SET: usize = writwell_evidence::contexts::MAX_SESSIONS;

const HELP: &str = "Writwell offline trace replay

  writwell replay validate --bundle <trace> --trusted-key <key> [--checkpoint <path>] [--json]
  writwell replay baseline --bundle <trace> --trusted-key <key> <--contract <path>|--contract-set <path>> [--checkpoint <path>] [--json]
  writwell replay compare --bundle <trace> --trusted-key <key> --contract <alternative> [--mode independent|sequential] [--checkpoint <path>] [--json]

Use a bundle captured with storage init --capture-replay. Analysis never dispatches tools.";

pub(crate) fn run(arguments: Vec<OsString>) -> io::Result<ExitCode> {
    let json = arguments.iter().any(|arg| arg == "--json");
    let Some((command, rest)) = arguments.split_first() else {
        println!("{HELP}");
        return Ok(ExitCode::SUCCESS);
    };
    let command = match command.to_str() {
        Some("--help" | "-h") if rest.is_empty() => {
            println!("{HELP}");
            return Ok(ExitCode::SUCCESS);
        }
        Some(command @ ("validate" | "baseline" | "compare")) => command,
        _ => return artifacts::failure(json, 2, "usage_error", HELP),
    };
    let accepted: &[&str] = match command {
        "validate" => &["--bundle", "--trusted-key", "--checkpoint"],
        "baseline" => &[
            "--bundle",
            "--trusted-key",
            "--checkpoint",
            "--contract",
            "--contract-set",
        ],
        _ => &[
            "--bundle",
            "--trusted-key",
            "--checkpoint",
            "--contract",
            "--mode",
        ],
    };
    let flags = match Flags::parse(rest, accepted) {
        Ok(flags) => flags,
        Err(error) => return artifacts::failure(json, 2, "usage_error", &error),
    };
    let mode_flag = flags.optional_path("--mode");
    let mode = match (command, mode_flag.and_then(|path| path.to_str())) {
        ("validate", _) => return evidence::verify(&flags),
        ("baseline", _) => Mode::Baseline,
        ("compare", None) if mode_flag.is_none() => Mode::Independent,
        ("compare", Some("independent")) => Mode::Independent,
        ("compare", Some("sequential")) => Mode::Sequential,
        _ => return artifacts::failure(json, 2, "usage_error", "invalid comparison mode"),
    };
    let policy_set = flags.optional_path("--contract-set");
    if command == "baseline" && flags.optional_path("--contract").is_some() == policy_set.is_some()
    {
        return artifacts::failure(
            json,
            2,
            "usage_error",
            "choose one original contract or an exact policy set",
        );
    }
    let result = (|| {
        let (bundle, key, checkpoint) = evidence::inputs(&flags)?;
        if let Some(path) = policy_set {
            let sources: Vec<String> = artifacts::typed(
                path,
                2 * MAX_POLICY_SET * MAX_CONTRACT_BYTES,
                MAX_POLICY_SET + 1,
            )?;
            if !(2..=MAX_POLICY_SET).contains(&sources.len()) {
                return Err("a contract set must contain two to eight YAML sources".into());
            }
            let candidates = sources
                .into_iter()
                .map(|source| compile(source.as_bytes()).map_err(|error| error.to_string()))
                .collect::<Result<Vec<_>, _>>()?;
            return analyze_context_baseline(&bundle, &key, checkpoint.as_ref(), &candidates)
                .map_err(|error| error.to_string());
        }
        let source = artifacts::read(flags.path("--contract")?, MAX_CONTRACT_BYTES)?;
        let contract = compile(&source).map_err(|error| error.to_string())?;
        analyze(&bundle, &key, checkpoint.as_ref(), &contract, mode)
            .map_err(|error| error.to_string())
    })();
    match result {
        Ok(report) => {
            if json {
                artifacts::print(&report)?;
            } else {
                println!(
                    "{:?} {:?}, {} authorization evaluations",
                    report.mode,
                    report.status,
                    report
                        .contexts
                        .as_ref()
                        .map_or(report.comparisons.len(), |analysis| analysis
                            .evaluations
                            .len())
                );
                if let Some(sequence) = report.first_divergence {
                    println!("First material divergence at receipt {sequence}");
                }
                if let Some(finding) = report.finding {
                    artifacts::print(&finding)?;
                }
                println!("{}", report.assumptions);
            }
            Ok(match report.status {
                Status::Inconclusive => ExitCode::from(4),
                Status::Mismatch => ExitCode::from(5),
                _ => ExitCode::SUCCESS,
            })
        }
        Err(error) => artifacts::failure(json, 3, "invalid_trace_or_contract", &error),
    }
}
