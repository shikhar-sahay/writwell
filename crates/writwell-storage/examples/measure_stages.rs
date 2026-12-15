use serde_json::json;
use std::{hint::black_box, sync::Arc, time::Instant};
use writwell_contract::{SessionSnapshot, Verdict, compile, evaluate};
use writwell_core::{Classification, DataFlow, Request, Selector, Timestamp};
use writwell_storage::{Authority, Authorization, Context, Database, Input, Outcome};

const POLICY: &str = include_str!("../../../contracts/examples/local-read.yaml");
const PIN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn sample<R>(operation: impl FnOnce() -> R) -> (R, f64) {
    let start = Instant::now();
    let result = operation();
    (result, start.elapsed().as_secs_f64() * 1000.0)
}

fn main() {
    let dir = tempfile::tempdir().expect("isolated directory");
    let mut result = Vec::new();
    for rule_count in [1, 64, 256] {
        let extras = (1..rule_count).map(|index| format!(
            "  - {{server: project-fs, tool: read_text_file, action: read, resource: notes/file-{index}.txt}}\n"
        )).collect::<String>();
        let source = POLICY
            .replace("denials:\n", &format!("{extras}denials:\n"))
            .replace("max_dispatches: 2", "max_dispatches: 105");
        let contract = Arc::new(compile(source.as_bytes()).expect("benchmark policy"));
        let session = "performance".parse().unwrap();
        let snapshot = SessionSnapshot::initial(&contract, session, Timestamp(100)).unwrap();
        let directory = dir.path().join(format!("trial-{rule_count}"));
        let database = Database::initialize(&directory.join("state.sqlite")).unwrap();
        let mut authority = Authority::initialize(
            database,
            Context {
                contract: contract.clone(),
                session: "performance".parse().unwrap(),
                configuration: [5; 32],
                approval_seconds: 60,
                max_records: 512,
            },
            Timestamp(100),
        )
        .unwrap();
        let mut policy = Vec::new();
        let mut authorization = Vec::new();
        let mut dispatch_intent = Vec::new();
        let mut outcome = Vec::new();
        for index in 0..105 {
            let request = Request {
                id: format!("benchmark-{index}").parse().unwrap(),
                selector: Selector {
                    server: "project-fs".parse().unwrap(),
                    tool: "read_text_file".parse().unwrap(),
                    action: "read".parse().unwrap(),
                    resource: "notes/overview.txt".parse().unwrap(),
                },
                flow: DataFlow::Local {
                    classification: Classification::Confidential,
                },
            };
            let at = Timestamp(101 + index);
            let (_, evaluation) = sample(|| {
                for _ in 0..1_000 {
                    assert_eq!(
                        black_box(evaluate(
                            black_box(&contract),
                            black_box(&snapshot),
                            black_box(&request),
                            at
                        ))
                        .verdict(),
                        Verdict::Allow
                    );
                }
            });
            let args = json!({"path":"notes/overview.txt","sample": index});
            let (reservation, authorization_time) = sample(|| {
                authority.authorize(
                    Input {
                        request: &request,
                        exposed_tool: "read_text_file",
                        fingerprint: PIN,
                        arguments: &args,
                    },
                    at,
                )
            });
            let Authorization::Reserved(reservation) = reservation.unwrap() else {
                panic!("expected reservation");
            };
            let (attempt, attempt_time) = sample(|| authority.attempt(&reservation, at));
            attempt.unwrap();
            let (finished, outcome_time) =
                sample(|| authority.finish(reservation.id(), Outcome::Success, at));
            finished.unwrap();
            if index >= 5 {
                policy.push(evaluation / 1_000.0);
                authorization.push(authorization_time);
                dispatch_intent.push(attempt_time);
                outcome.push(outcome_time);
            }
        }
        assert_eq!(authority.status(Timestamp(206)).unwrap()["consumed"], 105);
        result.push(json!({"allow_rules":rule_count, "policy_ms":policy,
            "signed_authorization_commit_ms":authorization, "signed_dispatch_intent_ms":dispatch_intent,
            "signed_outcome_commit_ms":outcome}));
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "format":"writwell.stage-benchmark/v1", "sqlite":writwell_storage::sqlite_version(),
            "warmup":5, "samples_per_stage":100, "durability":"wal_full", "workloads":result,
            "scope":"isolated storage and pure policy stages, with no upstream transport"
        }))
        .unwrap()
    );
}
