use crate::artifacts::{self, Flags};
use serde_json::json;
use std::{
    ffi::OsString,
    io,
    process::ExitCode,
    time::{SystemTime, UNIX_EPOCH},
};
use writwell_core::Timestamp;
use writwell_evidence::{Bundle, Checkpoint, Coverage, MAX_BUNDLE_BYTES, TrustedKey};
use writwell_runtime::config::Config;

const HELP: &str = "Writwell signed evidence

  writwell evidence key --config <path> [--out <path>]
  writwell evidence export --config <path> --out <bundle>
  writwell evidence checkpoint --config <path> --out <checkpoint>
  writwell evidence verify --bundle <path> --trusted-key <path> [--checkpoint <path>] [--json]

Key, export and checkpoint commands require the gateway to be stopped.
Retain the public key and any trusted checkpoint independently of the bundle.";

pub(crate) fn run(arguments: Vec<OsString>) -> io::Result<ExitCode> {
    let json = arguments.iter().any(|arg| arg == "--json");
    let Some((command, rest)) = arguments.split_first() else {
        println!("{HELP}");
        return Ok(ExitCode::SUCCESS);
    };
    match command.to_str() {
        Some("--help" | "-h") if rest.is_empty() => {
            println!("{HELP}");
            Ok(ExitCode::SUCCESS)
        }
        Some("rotate-key") => artifacts::failure(
            json,
            3,
            "unsupported",
            "in-place signing-key rotation is unsupported; initialize a separate chain",
        ),
        Some("verify") => {
            let flags = match Flags::parse(rest, &["--bundle", "--trusted-key", "--checkpoint"]) {
                Ok(flags) => flags,
                Err(error) => return artifacts::failure(json, 2, "usage_error", &error),
            };
            verify(&flags)
        }
        Some(command @ ("key" | "export" | "checkpoint")) => {
            let result = Flags::parse(rest, &["--config", "--out"])
                .and_then(|flags| export(command, &flags));
            match result {
                Ok(value) => {
                    artifacts::print(&value)?;
                    Ok(ExitCode::SUCCESS)
                }
                Err(error) => artifacts::failure(json, 3, "export_failed", &error),
            }
        }
        _ => artifacts::failure(json, 2, "usage_error", HELP),
    }
}

fn export(command: &str, flags: &Flags<'_>) -> Result<serde_json::Value, String> {
    let config = Config::load(flags.path("--config")?).map_err(|error| error.to_string())?;
    let authority = config.open_authority()?;
    match command {
        "key" => {
            let key = authority.public_key();
            if let Some(path) = flags.optional_path("--out") {
                artifacts::write(path, &key)?;
            }
            Ok(json!(key))
        }
        "checkpoint" => {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|_| "trusted clock unavailable")?;
            let checkpoint = authority
                .evidence_checkpoint(Timestamp(now.as_secs()))
                .map_err(|error| error.to_string())?;
            artifacts::write(flags.path("--out")?, &checkpoint)?;
            Ok(json!(checkpoint))
        }
        _ => {
            let bundle = authority
                .evidence_bundle()
                .map_err(|error| error.to_string())?;
            artifacts::write(flags.path("--out")?, &bundle)?;
            Ok(json!(bundle.manifest))
        }
    }
}

pub(crate) fn inputs(
    flags: &Flags<'_>,
) -> Result<(Bundle, TrustedKey, Option<Checkpoint>), String> {
    let bytes = artifacts::read(flags.path("--bundle")?, MAX_BUNDLE_BYTES)?;
    let bundle = Bundle::parse(&bytes).map_err(|error| error.to_string())?;
    let key = artifacts::typed(flags.path("--trusted-key")?, 4096, 100)?;
    let checkpoint = flags
        .optional_path("--checkpoint")
        .map(|path| artifacts::typed(path, 4096, 100))
        .transpose()?;
    Ok((bundle, key, checkpoint))
}

pub(crate) fn verify(flags: &Flags<'_>) -> io::Result<ExitCode> {
    let (bundle, key, checkpoint) = match inputs(flags) {
        Ok(inputs) => inputs,
        Err(error) => return artifacts::failure(flags.json, 3, "invalid_input", &error),
    };
    match writwell_evidence::verify(&bundle, &key, checkpoint.as_ref()) {
        Ok(report) => {
            if flags.json {
                artifacts::print(&report)?;
            } else {
                println!(
                    "Verified {} receipts through sequence {} ({})",
                    report.receipt_count, report.head.sequence, report.head.commitment
                );
                println!("{}", report.completeness_limit);
            }
            Ok(
                if report.coverage == Coverage::ValidPrefixIncompleteCheckpoint {
                    ExitCode::from(4)
                } else {
                    ExitCode::SUCCESS
                },
            )
        }
        Err(error) => {
            let status = if error == writwell_evidence::Error::Unsupported {
                "unsupported"
            } else {
                "invalid"
            };
            artifacts::failure(flags.json, 3, status, &error.to_string())
        }
    }
}
