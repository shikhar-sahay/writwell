use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{Arc, Barrier, Mutex},
};
use writwell_contract::{ReasonCode, WorkflowAction, WorkflowState, compile};
use writwell_core::{Classification, DataFlow, Request, Selector, Timestamp, WorkflowId};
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
    workflow: Option<WorkflowId>,
}

impl Fixture {
    fn begin(approval: bool) -> (Self, Authority) {
        Self::bound(approval, None)
    }

    fn bound(approval: bool, workflow: Option<WorkflowId>) -> (Self, Authority) {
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
        let capture = if workflow.is_some() {
            writwell_storage::Capture::AuthorizationMetadata
        } else {
            writwell_storage::Capture::EvidenceOnly
        };
        let authority = Authority::initialize_bound(
            db,
            context.clone(),
            Timestamp(100),
            capture,
            workflow.as_ref(),
        )
        .unwrap();
        (
            Self {
                _dir: dir,
                path,
                context,
                workflow,
            },
            authority,
        )
    }

    fn reopen(&self) -> Authority {
        Authority::open_bound(
            Database::open(&self.path).unwrap(),
            self.context.clone(),
            self.workflow.as_ref(),
        )
        .unwrap()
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

fn running_workflow(approval: bool) -> (Fixture, Authority, WorkflowId) {
    let id: WorkflowId = "workflow".parse().unwrap();
    let (fixture, mut owner) = Fixture::bound(approval, Some(id.clone()));
    owner
        .transition_workflow(&id, 0, WorkflowAction::Create, Timestamp(101))
        .unwrap();
    owner
        .transition_workflow(&id, 1, WorkflowAction::Activate, Timestamp(101))
        .unwrap();
    (fixture, owner, id)
}

#[test]
fn workflow_terminal_identity_and_reservation_recovery_survive_reopen() {
    let (fixture, mut owner, id) = running_workflow(false);
    let arguments = json!({"path":"notes/overview.txt","value":"synthetic"});
    let call = request("interrupted", false);
    let Authorization::Reserved(reservation) = owner
        .authorize(input(&call, &arguments), Timestamp(102))
        .unwrap()
    else {
        panic!("expected reservation");
    };
    owner.attempt(&reservation, Timestamp(102)).unwrap();
    drop(owner);
    assert!(
        Authority::open(
            Database::open(&fixture.path).unwrap(),
            fixture.context.clone()
        )
        .is_err()
    );
    let wrong: WorkflowId = "different".parse().unwrap();
    assert!(
        Authority::open_bound(
            Database::open(&fixture.path).unwrap(),
            fixture.context.clone(),
            Some(&wrong)
        )
        .is_err()
    );
    let mut wrong_session = fixture.context.clone();
    wrong_session.session = "other-session".parse().unwrap();
    assert!(
        Authority::open_bound(
            Database::open(&fixture.path).unwrap(),
            wrong_session,
            Some(&id)
        )
        .is_err()
    );
    let mut owner = fixture.reopen();
    assert_eq!(owner.recover(Timestamp(103)).unwrap(), 1);
    assert_eq!(owner.recover(Timestamp(103)).unwrap(), 0);
    assert!(
        owner
            .finish(reservation.id(), Outcome::Success, Timestamp(103))
            .is_err()
    );
    owner
        .transition_workflow(&id, 2, WorkflowAction::Terminate, Timestamp(103))
        .unwrap();
    assert!(
        owner
            .transition_workflow(&id, 3, WorkflowAction::Resume, Timestamp(103))
            .is_err()
    );
    let previous = owner.evidence_bundle().unwrap();
    drop(owner);
    let mut owner = fixture.reopen();
    let state = owner.status(Timestamp(104)).unwrap();
    assert_eq!(state["workflow"]["status"], "terminated");
    assert_eq!(state["consumed"], 1);
    assert_eq!(state["confidentiality"], "confidential");
    assert_eq!(state["unknown"], 1);
    assert!(matches!(
        owner
            .authorize(input(&request("after", false), &arguments), Timestamp(104))
            .unwrap(),
        Authorization::WorkflowInactive(WorkflowState::Terminated)
    ));
    assert!(owner.terminate(Timestamp(104)).is_err());
    let checkpoint = owner.evidence_checkpoint(Timestamp(104)).unwrap();
    assert_eq!(
        writwell_evidence::verify(&previous, &owner.public_key(), Some(&checkpoint))
            .unwrap()
            .coverage,
        writwell_evidence::Coverage::ValidPrefixIncompleteCheckpoint
    );
    writwell_evidence::verify(
        &owner.evidence_bundle().unwrap(),
        &owner.public_key(),
        Some(&checkpoint),
    )
    .unwrap();
}

#[test]
fn workflow_final_budget_unit_and_approval_termination_races_are_serialized() {
    let (_fixture, mut owner, _) = running_workflow(false);
    let first = request("first", false);
    let arguments = json!({"path":"notes/overview.txt","value":"first"});
    assert!(matches!(
        owner
            .authorize(input(&first, &arguments), Timestamp(102))
            .unwrap(),
        Authorization::Reserved(_)
    ));
    let owner = Arc::new(Mutex::new(owner));
    let ready = Arc::new(Barrier::new(2));
    let handles: Vec<_> = ["left", "right"]
        .into_iter()
        .map(|label| {
            let (owner, ready) = (owner.clone(), ready.clone());
            std::thread::spawn(move || {
                let call = request(label, false);
                let arguments = json!({"path":"notes/overview.txt","value":label});
                ready.wait();
                owner
                    .lock()
                    .unwrap()
                    .authorize(input(&call, &arguments), Timestamp(103))
                    .unwrap()
            })
        })
        .collect();
    let results: Vec<_> = handles
        .into_iter()
        .map(|handle| handle.join().unwrap())
        .collect();
    assert_eq!(
        results
            .iter()
            .filter(|value| matches!(value, Authorization::Reserved(_)))
            .count(),
        1
    );
    assert_eq!(
        results
            .iter()
            .filter(|value| matches!(value, Authorization::Denied(ReasonCode::BudgetExhausted)))
            .count(),
        1
    );
    assert_eq!(
        owner.lock().unwrap().status(Timestamp(104)).unwrap()["consumed"],
        2
    );

    let (_fixture, mut owner, id) = running_workflow(true);
    let pending = request("approved-or-terminated", true);
    assert!(matches!(
        owner
            .authorize(input(&pending, &arguments), Timestamp(102))
            .unwrap(),
        Authorization::Pending { .. }
    ));
    let detail = owner
        .show(Entries::Approvals, &pending.id, Timestamp(102))
        .unwrap();
    let digest = detail["digest"].as_str().unwrap().to_owned();
    let owner = Arc::new(Mutex::new(owner));
    let ready = Arc::new(Barrier::new(2));
    let review_owner = owner.clone();
    let review_ready = ready.clone();
    let request_id = pending.id.clone();
    let review = std::thread::spawn(move || {
        review_ready.wait();
        review_owner.lock().unwrap().review(
            &request_id,
            &digest,
            ReviewAction::Approve,
            Timestamp(103),
        )
    });
    ready.wait();
    owner
        .lock()
        .unwrap()
        .transition_workflow(&id, 2, WorkflowAction::Terminate, Timestamp(103))
        .unwrap();
    let reviewed = review.join().unwrap();
    assert!(reviewed.is_ok() || matches!(reviewed, Err(StorageError::State)));
    let mut owner = owner.lock().unwrap();
    assert_eq!(
        owner
            .show(Entries::Approvals, &pending.id, Timestamp(104))
            .unwrap()["approval"],
        "expired"
    );
    assert!(matches!(
        owner
            .authorize(input(&pending, &arguments), Timestamp(104))
            .unwrap(),
        Authorization::WorkflowInactive(WorkflowState::Terminated)
    ));
    assert_eq!(owner.status(Timestamp(104)).unwrap()["consumed"], 0);
}

#[test]
fn workflow_attempt_cannot_cross_pause_resume_or_expiry() {
    let (fixture, mut owner, id) = running_workflow(false);
    let arguments = json!({"path":"notes/overview.txt","value":"synthetic"});
    let call = request("before-pause", false);
    let Authorization::Reserved(reservation) = owner
        .authorize(input(&call, &arguments), Timestamp(102))
        .unwrap()
    else {
        panic!("expected reservation");
    };
    owner
        .transition_workflow(&id, 2, WorkflowAction::Pause, Timestamp(103))
        .unwrap();
    owner
        .transition_workflow(&id, 3, WorkflowAction::Resume, Timestamp(103))
        .unwrap();
    assert!(owner.attempt(&reservation, Timestamp(103)).is_err());
    owner
        .finish(reservation.id(), Outcome::StoppedBeforeSend, Timestamp(103))
        .unwrap();
    let expiry = Timestamp(
        owner.status(Timestamp(104)).unwrap()["expires_at"]
            .as_u64()
            .unwrap(),
    );
    let next = request("next", false);
    let different = json!({"path":"notes/overview.txt","value":"different"});
    let Authorization::Reserved(reservation) = owner
        .authorize(input(&next, &different), Timestamp(expiry.0 - 1))
        .unwrap()
    else {
        panic!("expected reservation");
    };
    assert!(owner.attempt(&reservation, expiry).is_err());
    drop(owner);
    let mut owner = fixture.reopen();
    assert_eq!(owner.recover(expiry).unwrap(), 1);
    assert_eq!(
        owner.status(expiry).unwrap()["workflow"]["status"],
        "expired"
    );
    assert_eq!(owner.status(expiry).unwrap()["consumed"], 2);
    assert!(matches!(
        owner
            .authorize(input(&request("too-late", false), &arguments), expiry)
            .unwrap(),
        Authorization::WorkflowInactive(WorkflowState::Expired)
    ));
}
