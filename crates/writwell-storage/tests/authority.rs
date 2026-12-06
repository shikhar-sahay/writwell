use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{Arc, Barrier, Mutex},
};
use writwell_contract::{ReasonCode, compile};
use writwell_core::{Classification, DataFlow, Request, Selector, Timestamp};
use writwell_storage::{
    Authority, Authorization, Context, Database, Entries, Input, Outcome, ReviewAction,
    StorageError,
};

const READ: &str = include_str!("../../../contracts/examples/local-read.yaml");
const UPDATE: &str = include_str!("../../../contracts/examples/approved-update.yaml");
const PIN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

struct Fixture {
    _dir: tempfile::TempDir,
    path: PathBuf,
    context: Context,
}

impl Fixture {
    fn begin(approval: bool) -> (Self, Authority) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state").join("test.sqlite");
        let source = if approval {
            UPDATE.replace("max_dispatches: 1", "max_dispatches: 3")
        } else {
            READ.to_owned()
        };
        let context = Context {
            contract: Arc::new(compile(source.as_bytes()).unwrap()),
            session: "test".parse().unwrap(),
            configuration: [41; 32],
            approval_seconds: 10,
            max_records: 100,
        };
        let db = Database::initialize(&path).unwrap();
        let authority = Authority::initialize(db, context.clone(), Timestamp(100)).unwrap();
        (
            Self {
                _dir: dir,
                path,
                context,
            },
            authority,
        )
    }

    fn reopen(&self) -> Authority {
        Authority::open(Database::open(&self.path).unwrap(), self.context.clone()).unwrap()
    }
}

fn request(id: &str, approval: bool) -> Request {
    Request {
        id: id.parse().unwrap(),
        selector: Selector {
            server: "project-fs".parse().unwrap(),
            tool: if approval {
                "edit_file"
            } else {
                "read_text_file"
            }
            .parse()
            .unwrap(),
            action: if approval { "update" } else { "read" }.parse().unwrap(),
            resource: "notes/overview.txt".parse().unwrap(),
        },
        flow: DataFlow::Local {
            classification: Classification::Confidential,
        },
    }
}

fn input<'a>(request: &'a Request, arguments: &'a Value) -> Input<'a> {
    Input {
        request,
        exposed_tool: "fixture",
        fingerprint: PIN,
        arguments,
    }
}

fn approve(authority: &mut Authority, request: &Request, at: u64, action: ReviewAction) {
    let detail = authority
        .show(Entries::Approvals, &request.id, Timestamp(at))
        .unwrap();
    authority
        .review(
            &request.id,
            detail["digest"].as_str().unwrap(),
            action,
            Timestamp(at),
        )
        .unwrap();
}

#[test]
fn committed_usage_and_unknown_execution_survive_reopening() {
    let (fixture, mut authority) = Fixture::begin(false);
    let arguments = json!({"path":"notes/overview.txt","value":"test"});
    let first = request("first", false);
    assert!(matches!(
        authority
            .authorize(input(&first, &arguments), Timestamp(101))
            .unwrap(),
        Authorization::Reserved(_)
    ));
    drop(authority);
    let mut authority = fixture.reopen();
    assert_eq!(authority.recover(Timestamp(102)).unwrap(), 1);
    assert_eq!(authority.recover(Timestamp(103)).unwrap(), 0);
    let status = authority.status(Timestamp(103)).unwrap();
    assert_eq!(status["remaining"], 1);
    assert_eq!(status["confidentiality"], "confidential");
    assert_eq!(
        authority
            .show(Entries::Executions, &first.id, Timestamp(103))
            .unwrap()["phase"],
        "recovered_unknown"
    );
    assert!(matches!(
        authority
            .authorize(input(&request("other", false), &arguments), Timestamp(104))
            .unwrap(),
        Authorization::Duplicate
    ));
    assert!(matches!(
        authority.status(Timestamp(90)),
        Err(StorageError::Clock)
    ));
}

#[test]
fn approval_binding_and_single_use_persist_across_restart() {
    let (fixture, mut authority) = Fixture::begin(true);
    let original = request("initial", true);
    let concrete = json!({"value":"one","path":"notes/overview.txt"});
    assert!(matches!(
        authority
            .authorize(input(&original, &concrete), Timestamp(101))
            .unwrap(),
        Authorization::Pending { .. }
    ));
    drop(authority);
    let mut authority = fixture.reopen();
    approve(&mut authority, &original, 102, ReviewAction::Approve);
    assert!(matches!(
        authority
            .authorize(
                input(&request("different", true), &json!({"value":"two"})),
                Timestamp(103)
            )
            .unwrap(),
        Authorization::Pending { .. }
    ));
    let reordered = json!({"path":"notes/overview.txt","value":"one"});
    let Authorization::Reserved(reserved) = authority
        .authorize(input(&request("retry", true), &reordered), Timestamp(104))
        .unwrap()
    else {
        panic!("expected one authorization");
    };
    assert_eq!(reserved.id(), "initial");
    authority.attempt(&reserved, Timestamp(104)).unwrap();
    assert!(authority.attempt(&reserved, Timestamp(104)).is_err());
    authority
        .finish(reserved.id(), Outcome::Success, Timestamp(105))
        .unwrap();
    drop(authority);
    let mut authority = fixture.reopen();
    assert!(matches!(
        authority
            .authorize(input(&request("replay", true), &concrete), Timestamp(106))
            .unwrap(),
        Authorization::ApprovalUnavailable
    ));
    assert_eq!(authority.status(Timestamp(106)).unwrap()["consumed"], 1);
}

#[test]
fn competing_approval_consumers_get_one_committed_reservation() {
    let (_fixture, mut authority) = Fixture::begin(true);
    let original = request("initial", true);
    let arguments = json!({"path":"notes/overview.txt"});
    authority
        .authorize(input(&original, &arguments), Timestamp(101))
        .unwrap();
    approve(&mut authority, &original, 102, ReviewAction::Approve);
    let authority = Mutex::new(authority);
    let barrier = Barrier::new(12);
    let wins = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..12)
            .map(|index| {
                let (authority, barrier, arguments) = (&authority, &barrier, &arguments);
                scope.spawn(move || {
                    let request = request(&format!("request-{index}"), true);
                    barrier.wait();
                    matches!(
                        authority
                            .lock()
                            .unwrap()
                            .authorize(input(&request, arguments), Timestamp(103))
                            .unwrap(),
                        Authorization::Reserved(_)
                    )
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|worker| usize::from(worker.join().unwrap()))
            .sum::<usize>()
    });
    assert_eq!(wins, 1);
    assert_eq!(
        authority
            .into_inner()
            .unwrap()
            .status(Timestamp(104))
            .unwrap()["consumed"],
        1
    );
}

#[test]
fn denied_revoked_expired_and_terminated_are_terminal() {
    let (_fixture, mut authority) = Fixture::begin(true);
    for (id, which) in [
        ("denied", Some(ReviewAction::Deny)),
        ("revoked", Some(ReviewAction::Revoke)),
        ("expired", None),
    ] {
        let request = request(id, true);
        let arguments = json!({"value":id});
        authority
            .authorize(input(&request, &arguments), Timestamp(101))
            .unwrap();
        if let Some(which) = which {
            if matches!(which, ReviewAction::Revoke) {
                approve(&mut authority, &request, 101, ReviewAction::Approve);
            }
            approve(&mut authority, &request, 101, which);
        }
    }
    for id in ["denied", "revoked", "expired"] {
        let candidate = request("retry", true);
        assert!(matches!(
            authority
                .authorize(input(&candidate, &json!({"value":id})), Timestamp(111))
                .unwrap(),
            Authorization::ApprovalUnavailable
        ));
        assert_eq!(
            authority
                .show(Entries::Approvals, &id.parse().unwrap(), Timestamp(111))
                .unwrap()["approval"],
            id
        );
    }
    authority.terminate(Timestamp(112)).unwrap();
    assert!(matches!(
        authority
            .authorize(input(&request("new", true), &json!({})), Timestamp(113))
            .unwrap(),
        Authorization::Denied(ReasonCode::SessionTerminated)
    ));
    assert_eq!(authority.status(Timestamp(114)).unwrap()["consumed"], 0);
}

#[test]
fn identity_and_sqlite_contention_fail_closed() {
    let (fixture, mut authority) = Fixture::begin(false);
    let external = rusqlite::Connection::open(&fixture.path).unwrap();
    external.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(
        authority
            .authorize(input(&request("first", false), &json!({})), Timestamp(101))
            .is_err()
    );
    external.execute_batch("ROLLBACK").unwrap();
    assert_eq!(authority.status(Timestamp(102)).unwrap()["consumed"], 0);
    drop(authority);
    let mut changed = fixture.context.clone();
    changed.configuration[0] ^= 1;
    assert!(matches!(
        Authority::open(Database::open(&fixture.path).unwrap(), changed),
        Err(StorageError::Incompatible)
    ));
    assert_eq!(
        fixture.reopen().status(Timestamp(103)).unwrap()["consumed"],
        0
    );
}
