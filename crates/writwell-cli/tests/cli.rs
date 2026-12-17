use std::process::{Command, Output};

fn invoke(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_writwell"))
        .args(args)
        .output()
        .expect("run built writwell binary")
}

#[test]
fn help_lists_the_available_command() {
    let output = invoke(&["--help"]);

    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let text = String::from_utf8(output.stdout).expect("UTF-8 help");
    assert!(text.contains("Usage: writwell"));
    assert!(text.contains("status"));
}

#[test]
fn version_matches_the_package_version() {
    let output = invoke(&["--version"]);

    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert_eq!(
        output.stdout,
        format!("writwell {}\n", env!("CARGO_PKG_VERSION")).as_bytes()
    );
}

#[test]
fn status_discloses_the_m5_scope() {
    let output = invoke(&["status"]);

    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).expect("UTF-8 status");
    assert!(text.contains("M5"));
    assert!(text.contains("M7 — Durable Multi-Tool Workflow Authorization"));
    assert!(text.contains("authenticated local workstation"));
    assert!(text.contains("MCP 2026-07-28"));
}

#[test]
fn unsupported_commands_and_extra_arguments_fail() {
    for args in [&["enforce"][..], &["status", "extra"][..]] {
        let output = invoke(args);

        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("--help"));
    }
}
