mod artifacts;
mod contract;
mod evidence;
mod gateway;
mod management;
mod operator;
mod replay;
mod verify;
mod workstation;

use std::env;
use std::ffi::OsStr;
use std::io::{self, Write};
use std::process::ExitCode;

const NAME: &str = "writwell";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const HELP: &str = "Writwell — Autonomy, duly authorized.

Usage: writwell [OPTIONS | COMMAND]

Commands:
  status          Display the current development milestone
  contract        Validate, inspect, digest or evaluate a contract
  gateway         Validate, inspect or serve an MCP stdio gateway
  storage         Explicitly initialize durable authorization
  operator        Manage local credentials and review requests
  evidence        Export and independently verify signed evidence
  replay          Reevaluate signed authorization traces offline
  verify          Explore bounded authorization scenarios
  workstation     Serve the authenticated local workstation

Options:
  -h, --help      Print help
  -V, --version   Print version";
const STATUS: &str = "Writwell development status
M8 — Trusted server and policy management
Managed workflows pin immutable configurations and can select defaults for future contexts.
M7 — Durable Multi-Tool Workflow Authorization
The M5 Connected Operator Workstation now manages workflow lifecycle and shared security state.
The MCP 2026-07-28 gateway signs durable authorization and operator approval records.
The authenticated local workstation connects to the gateway and runs offline evidence, replay and bounded analysis.";

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            let _ = writeln!(io::stderr().lock(), "{NAME}: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<ExitCode> {
    let mut args = env::args_os().skip(1);
    let argument = args.next();
    if argument.as_deref() == Some(OsStr::new("contract")) {
        return contract::run(args.collect());
    }
    if argument.as_deref() == Some(OsStr::new("gateway")) {
        return gateway::run(args.collect());
    }
    if argument.as_deref() == Some(OsStr::new("storage")) {
        return operator::storage(args.collect());
    }
    if argument.as_deref() == Some(OsStr::new("verify")) {
        return verify::run(args.collect());
    }
    if argument.as_deref() == Some(OsStr::new("replay")) {
        return replay::run(args.collect());
    }
    if argument.as_deref() == Some(OsStr::new("evidence")) {
        return evidence::run(args.collect());
    }
    if argument.as_deref() == Some(OsStr::new("workstation")) {
        return workstation::run(args.collect());
    }
    if argument.as_deref() == Some(OsStr::new("operator")) {
        return operator::operator(args.collect());
    }
    if args.next().is_some() {
        return usage_error("expected a single option or command");
    }

    let mut output = io::stdout().lock();
    match argument.as_deref().and_then(|value| value.to_str()) {
        None if argument.is_none() => writeln!(output, "{HELP}")?,
        Some("-h" | "--help") => writeln!(output, "{HELP}")?,
        Some("-V" | "--version") => writeln!(output, "{NAME} {VERSION}")?,
        Some("status") => writeln!(output, "{STATUS}")?,
        _ => return usage_error("unknown option or command"),
    }
    Ok(ExitCode::SUCCESS)
}

fn usage_error(message: &str) -> io::Result<ExitCode> {
    writeln!(io::stderr().lock(), "{NAME}: {message}. See --help.")?;
    Ok(ExitCode::from(2))
}
