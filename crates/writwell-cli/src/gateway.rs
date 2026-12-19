use std::{
    ffi::OsString,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};
use writwell_runtime::{config::Config, http_health, inspect, serve, serve_http};

const HELP: &str = "Run the MCP 2026-07-28 tools gateway on stdio or loopback HTTP.

Usage:
  writwell gateway validate --config <path>
  writwell gateway inspect --config <path>
  writwell gateway serve --config <path>
  writwell gateway serve-http --config <path>
  writwell gateway health --config <path>

validate checks local configuration and contract without starting processes.
inspect starts operator-configured processes to discover candidate fingerprints.
serve-http starts the configured loopback HTTP listener without attaching stdio.
Both serve commands accept --deployment <path> after --config for a signed restart-only selection.
serve requires explicitly initialized durable state and commits authorization before forwarding tool calls.";

pub(crate) fn run(args: Vec<OsString>) -> io::Result<ExitCode> {
    if args.len() == 1 && (args[0] == "--help" || args[0] == "-h") {
        writeln!(io::stdout().lock(), "{HELP}")?;
        return Ok(ExitCode::SUCCESS);
    }
    let [command, flag, path, rest @ ..] = args.as_slice() else {
        return usage();
    };
    let Some(command @ ("validate" | "inspect" | "serve" | "serve-http" | "health")) =
        command.to_str()
    else {
        return usage();
    };
    if flag != "--config" {
        return usage();
    }
    let load =
        |path: &std::ffi::OsStr| Config::load(Path::new(path)).map_err(|error| error.to_string());
    let config = match (command, rest) {
        (_, []) => load(path),
        ("serve" | "serve-http", [deployment, candidate]) if deployment == "--deployment" => {
            load(path).and_then(|base| base.with_deployment(load(candidate)?))
        }
        _ => return usage(),
    };
    let config = match config {
        Ok(config) => config,
        Err(error) => {
            writeln!(
                io::stderr().lock(),
                "writwell gateway configuration: {error}"
            )?;
            return Ok(ExitCode::from(3));
        }
    };
    if command == "validate" {
        writeln!(
            io::stdout().lock(),
            "Valid gateway configuration. Session {}. Bindings {}. Contract {}. Upstream verification pending.",
            config.session_id(),
            config.binding_count(),
            config.contract().digest()
        )?;
        return Ok(ExitCode::SUCCESS);
    }

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let result = if command == "inspect" {
        match runtime.block_on(inspect(&config)) {
            Ok(candidates) => {
                let mut output = io::stdout().lock();
                serde_json::to_writer_pretty(&mut output, &candidates).map_err(io::Error::other)?;
                writeln!(output)?;
                Ok(())
            }
            Err(error) => Err(error),
        }
    } else if command == "health" {
        runtime.block_on(http_health(&config))
    } else if command == "serve-http" {
        runtime.block_on(serve_http(config))
    } else {
        runtime.block_on(serve(
            config,
            tokio::io::BufReader::new(tokio::io::stdin()),
            tokio::io::stdout(),
        ))
    };
    // A disconnected or idle console can leave the stdio read worker blocked.
    // The gateway has already closed and reaped its upstreams at this point.
    runtime.shutdown_background();
    match result {
        Ok(()) => Ok(ExitCode::SUCCESS),
        Err(error) => {
            writeln!(io::stderr().lock(), "writwell gateway: {error}")?;
            Ok(ExitCode::FAILURE)
        }
    }
}

fn usage() -> io::Result<ExitCode> {
    writeln!(
        io::stderr().lock(),
        "writwell gateway: invalid arguments. See writwell gateway --help."
    )?;
    Ok(ExitCode::from(2))
}
