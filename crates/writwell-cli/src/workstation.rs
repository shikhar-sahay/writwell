use crate::{artifacts::Flags, usage_error};
use std::{
    ffi::OsString,
    io,
    path::{Path, PathBuf},
    process::ExitCode,
};
use writwell_runtime::config::Config;

const HELP: &str =
    "writwell workstation serve --config <gateway.json> [--assets <path>] [--port <0-65535>] [--lifetime <terminal|stdin>] [--scoped-credential <path>]
Serve the operator workstation on IPv4 loopback. Use the one-use code printed at startup.";

pub(crate) fn run(args: Vec<OsString>) -> io::Result<ExitCode> {
    if args
        .first()
        .is_none_or(|arg| arg == "--help" || arg == "-h")
    {
        println!("{HELP}");
        return Ok(ExitCode::SUCCESS);
    }
    let Some((command, flags)) = args.split_first() else {
        return usage_error(HELP);
    };
    if command != "serve" {
        return usage_error(HELP);
    }
    let flags = match Flags::parse(
        flags,
        &[
            "--config",
            "--assets",
            "--port",
            "--lifetime",
            "--scoped-credential",
        ],
    ) {
        Ok(flags) if !flags.json => flags,
        _ => return usage_error(HELP),
    };
    let config_path = match flags.path("--config") {
        Ok(path) => path,
        Err(error) => return usage_error(&error),
    };
    let assets = flags
        .optional_path("--assets")
        .map(Path::to_path_buf)
        .map_or_else(default_assets, Ok)?;
    let port = match flags.optional_path("--port") {
        None => 3217,
        Some(value) => match value.to_str().and_then(|value| value.parse::<u16>().ok()) {
            Some(port) => port,
            None => return usage_error("invalid workstation port"),
        },
    };
    let stop_on_eof = match flags.optional_path("--lifetime") {
        None => false,
        Some(value) if value == Path::new("terminal") => false,
        Some(value) if value == Path::new("stdin") => true,
        Some(_) => return usage_error("invalid workstation lifetime"),
    };
    let credential = flags
        .optional_path("--scoped-credential")
        .map(Path::to_path_buf);
    let config = Config::load(config_path).map_err(io::Error::other)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        if stop_on_eof {
            let (closed, wait) = tokio::sync::oneshot::channel();
            std::thread::Builder::new()
                .name("workstation-lifetime".into())
                .spawn(move || {
                    let _ = io::copy(&mut io::stdin().lock(), &mut io::sink());
                    let _ = closed.send(());
                })?;
            writwell_api::serve_scoped_until(config, &assets, port, credential, async {
                let _ = wait.await;
            })
            .await
        } else {
            writwell_api::serve_scoped_until(config, &assets, port, credential, async {
                let _ = tokio::signal::ctrl_c().await;
            })
            .await
        }
        .map_err(io::Error::other)
    })?;
    Ok(ExitCode::SUCCESS)
}

fn default_assets() -> io::Result<PathBuf> {
    let executable = std::env::current_exe()?;
    let beside_executable = executable.with_file_name("workstation");
    if beside_executable.is_dir() {
        Ok(beside_executable)
    } else {
        Ok(PathBuf::from("frontend/dist"))
    }
}
