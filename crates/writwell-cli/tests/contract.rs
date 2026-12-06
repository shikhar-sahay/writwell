use serde_json::Value;
use std::process::{Command, Output};

const READ: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../contracts/examples/local-read.yaml"
);
const UPDATE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../contracts/examples/approved-update.yaml"
);
const INVALID: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/duplicate.yaml");
const EXPECTED_DIGEST: &str = "0d87fc33bb6af36aa3427d596269457eeb82abe40e965e24713433bcc8112a76";

fn invoke(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_writwell"))
        .arg("contract")
        .args(args)
        .output()
        .unwrap()
}

fn stdout_json(output: &Output, status: i32) -> Value {
    assert_eq!(output.status.code(), Some(status), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

fn stderr_json(output: &Output, status: i32) -> Value {
    assert_eq!(output.status.code(), Some(status), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    serde_json::from_slice(&output.stderr).unwrap()
}

fn eval(path: &str, overrides: [(&str, &str); 3], extra: &[&str]) -> Output {
    let mut args = vec![
        "evaluate",
        path,
        "--json",
        "--server",
        "project-fs",
        "--tool",
        "read_text_file",
        "--action",
        "read",
        "--resource",
        "notes/overview.txt",
        "--session",
        "test-session",
        "--request",
        "test-request",
        "--classification",
        "public",
        "--at",
        "100",
    ];
    for (flag, value) in overrides {
        let index = args.iter().position(|entry| *entry == flag).unwrap();
        args[index + 1] = value;
    }
    args.extend_from_slice(extra);
    invoke(&args)
}

#[test]
fn validate_inspect_and_digest_share_compiled_identity() {
    let validation = stdout_json(&invoke(&["validate", READ, "--json"]), 0);
    let inspection = stdout_json(&invoke(&["inspect", READ, "--json"]), 0);
    let digest = stdout_json(&invoke(&["digest", READ, "--json"]), 0);
    assert_eq!(validation["valid"], true);
    assert_eq!(validation["digest"], EXPECTED_DIGEST);
    assert_eq!(inspection["digest"], EXPECTED_DIGEST);
    assert_eq!(
        inspection["policy"]["permissions"][0]["tool"],
        "read_text_file"
    );
    assert_eq!(
        inspection["policy"]["session"]["max_duration_seconds"],
        3600
    );
    assert_eq!(digest["digest"], EXPECTED_DIGEST);

    let human = invoke(&["digest", READ]);
    assert_eq!(human.status.code(), Some(0));
    assert_eq!(human.stdout, format!("{EXPECTED_DIGEST}\n").as_bytes());
}

#[test]
fn evaluates_real_allow_default_deny_and_explicit_deny() {
    for (resource, status, verdict, reason) in [
        ("notes/overview.txt", 0, "allow", "permission_matched"),
        ("notes/private.txt", 4, "deny", "explicit_deny"),
        ("notes/other.txt", 4, "deny", "default_deny"),
    ] {
        let output = eval(
            READ,
            [
                ("--resource", resource),
                ("--tool", "read_text_file"),
                ("--action", "read"),
            ],
            &[],
        );
        let decision = stdout_json(&output, status);
        assert_eq!(decision["verdict"], verdict);
        assert_eq!(decision["reason"], reason);
        assert_eq!(decision["state"]["reserved_dispatches"], 0);
        assert_eq!(decision["dispatched"], false);
    }
}

#[test]
fn prints_bound_approval_challenge_with_its_own_exit_code() {
    let output = eval(
        UPDATE,
        [
            ("--tool", "edit_file"),
            ("--action", "update"),
            ("--at", "110"),
        ],
        &["--created-at", "100"],
    );
    let decision = stdout_json(&output, 5);
    assert_eq!(decision["verdict"], "approval_required");
    assert_eq!(decision["challenge"]["session_id"], "test-session");
    assert_eq!(decision["challenge"]["request"]["id"], "test-request");
    assert_eq!(
        decision["challenge"]["request"]["selector"]["server"],
        "project-fs"
    );
    assert_eq!(
        decision["challenge"]["request"]["selector"]["tool"],
        "edit_file"
    );
    assert_eq!(decision["challenge"]["rule"]["kind"], "approval");
    assert_eq!(decision["challenge"]["session_revision"], 0);
    assert_eq!(decision["challenge"]["expires_at"], 410);
    assert_eq!(
        decision["challenge"]["contract_digest"],
        decision["contract_digest"]
    );
    assert_eq!(decision["dispatched"], false);
}

#[test]
fn supplied_time_and_registered_destination_reach_policy() {
    let output = eval(
        READ,
        [
            ("--tool", "read_text_file"),
            ("--action", "read"),
            ("--at", "3600"),
        ],
        &["--created-at", "0"],
    );
    assert_eq!(stdout_json(&output, 4)["reason"], "session_expired");

    let output = eval(
        UPDATE,
        [
            ("--tool", "edit_file"),
            ("--action", "update"),
            ("--classification", "confidential"),
        ],
        &["--destination", "review-note"],
    );
    assert_eq!(stdout_json(&output, 4)["reason"], "prohibited_transfer");
}

#[test]
fn reports_validation_usage_and_io_failures_without_mixing_streams() {
    let invalid = stderr_json(&invoke(&["validate", INVALID, "--json"]), 3);
    assert_eq!(invalid["error"]["kind"], "invalid_contract");
    assert_eq!(invalid["error"]["code"], "duplicate_key");
    assert_eq!(invalid["error"]["line"], 2);
    let missing = stderr_json(&invoke(&["digest", "missing-contract.yaml", "--json"]), 1);
    assert_eq!(missing["error"]["kind"], "input_io");
    for args in [
        &["evaluate", READ, "--json", "--approved"][..],
        &["evaluate", READ, "--json", "--at", "-1"][..],
        &["evaluate", READ, "--json", "--at", "5", "--at", "6"][..],
        &["evaluate", READ, "--json", "--at", "1"][..],
    ] {
        let error = stderr_json(&invoke(args), 2);
        assert_eq!(error["error"]["kind"], "usage");
    }
}

#[test]
fn human_help_and_evaluation_explain_scope() {
    let help = invoke(&["--help"]);
    assert!(help.status.success());
    assert!(
        String::from_utf8_lossy(&help.stdout)
            .contains("without reserving budget or dispatching tools")
    );
    let evaluated = invoke(&[
        "evaluate",
        READ,
        "--server",
        "project-fs",
        "--tool",
        "read_text_file",
        "--action",
        "read",
        "--resource",
        "notes/overview.txt",
        "--session",
        "test-session",
        "--request",
        "test-request",
        "--classification",
        "public",
        "--at",
        "100",
    ]);
    assert!(evaluated.status.success());
    assert!(String::from_utf8_lossy(&evaluated.stdout).contains("No upstream dispatch"));
}
