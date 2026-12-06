use std::env;
use std::io::{self, Write};
use std::process::ExitCode;

const NAME: &str = "writwell";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const HELP: &str = "Writwell — Autonomy, duly authorized.

Usage: writwell [OPTIONS | COMMAND]

Commands:
  status          Display the current development milestone

Options:
  -h, --help      Print help
  -V, --version   Print version";
const STATUS: &str = "Writwell development status
M0 — Foundation & Architecture
Security enforcement and MCP mediation are unavailable in this build.";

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
