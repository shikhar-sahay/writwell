use std::{
    num::NonZeroUsize,
    sync::{Arc, Barrier},
    thread,
};
use writwell_contract::{
    ReasonCode, ReservationOutcome, Session, SessionError, SessionStore, Verdict, compile,
};
use writwell_core::{Classification, DataFlow, Request, Selector, Timestamp};

const READ: &str = include_str!("../../../contracts/examples/local-read.yaml");
const UPDATE: &str = include_str!("../../../contracts/examples/approved-update.yaml");

fn start(source: &str) -> Arc<Session> {
    let store = SessionStore::new(NonZeroUsize::MIN);
    store
        .create(
            Arc::new(compile(source.as_bytes()).unwrap()),
            "fixture-session".parse().unwrap(),
            Timestamp(10),
        )
        .unwrap()
}

fn read(id: &str) -> Request {
    Request {
        id: id.parse().unwrap(),
        selector: Selector {
            server: "project-fs".parse().unwrap(),
            tool: "read_text_file".parse().unwrap(),
            action: "read".parse().unwrap(),
            resource: "notes/overview.txt".parse().unwrap(),
        },
        flow: DataFlow::Local {
            classification: Classification::Public,
        },
    }
}

fn assert_denied(outcome: ReservationOutcome, reason: ReasonCode) {
    let ReservationOutcome::Rejected(decision) = outcome else {
        panic!("expected denial, got {outcome:?}");
    };
    assert_eq!(decision.verdict(), Verdict::Deny);
    assert_eq!(decision.reason(), reason);
}

#[test]
fn creation_binds_contract_and_keeps_registered_identities_unique() {
    let contract = Arc::new(compile(READ.as_bytes()).unwrap());
    let store = SessionStore::new(NonZeroUsize::MIN);
    let id = "fixture-session".parse().unwrap();
    assert!(matches!(
        store.create(Arc::clone(&contract), id, Timestamp(u64::MAX)),
        Err(SessionError::TimestampOverflow),
    ));
    let id = "fixture-session".parse().unwrap();
    let session = store
        .create(Arc::clone(&contract), id, Timestamp(10))
        .unwrap();
    let id = "fixture-session".parse().unwrap();
    assert!(Arc::ptr_eq(&session, &store.get(&id).unwrap().unwrap()));

    let ReservationOutcome::Reserved(reservation) =
        session.reserve(&read("record"), 0, Timestamp(10)).unwrap()
    else {
        panic!("expected reservation");
    };
    assert_eq!(reservation.contract_digest, contract.digest());
    assert_eq!(reservation.session_id, id);
    assert_eq!(reservation.request_id.to_string(), "record");
    assert_eq!(reservation.session_revision, 1);
    assert_eq!(reservation.reserved_at, Timestamp(10));

    session.terminate(1, Timestamp(11)).unwrap();
    let changed = Arc::new(compile(UPDATE.as_bytes()).unwrap());
    assert!(matches!(
        store.create(changed, id, Timestamp(11)),
        Err(SessionError::SessionIdInUse),
    ));
    assert!(matches!(
        store.create(contract, "new".parse().unwrap(), Timestamp(11)),
        Err(SessionError::StoreFull),
    ));
}

#[test]
fn duplicates_conflicts_stale_revisions_and_budget_are_enforced() {
    let session = start(READ);
    let request = read("first");
    let second = read("second");
    assert!(matches!(
        session.reserve(&request, 0, Timestamp(10)),
        Ok(ReservationOutcome::Reserved(_)),
    ));
    assert_eq!(
        session.reserve(&request, 0, Timestamp(10)),
        Err(SessionError::DuplicateRequest)
    );
    let mut conflict = request;
    conflict.flow = DataFlow::Local {
        classification: Classification::Confidential,
    };
    assert_eq!(
        session.reserve(&conflict, 1, Timestamp(11)),
        Err(SessionError::ConflictingRequestId)
    );
    assert_eq!(
        session.reserve(&second, 0, Timestamp(11)),
        Err(SessionError::StaleRevision)
    );
    assert!(matches!(
        session.reserve(&second, 1, Timestamp(11)),
        Ok(ReservationOutcome::Reserved(_)),
    ));
    let full = session.snapshot().unwrap();
    assert_denied(
        session
            .reserve(&read("third"), full.revision(), Timestamp(12))
            .unwrap(),
        ReasonCode::BudgetExhausted,
    );
    assert_eq!(full.reserved_dispatches(), 2);
    assert_eq!(session.snapshot().unwrap(), full);
}

#[test]
fn expiration_termination_and_clock_rollback_preserve_state() {
    let expired = start(READ);
    let before = expired.snapshot().unwrap();
    let at = before.expires_at();
    assert_denied(
        expired.reserve(&read("request"), 0, at).unwrap(),
        ReasonCode::SessionExpired,
    );
    let after_expiry = expired.snapshot().unwrap();
    assert_eq!(after_expiry.revision(), 1);
    assert_eq!(after_expiry.reserved_dispatches(), 0);
    assert_eq!(after_expiry.confidentiality(), before.confidentiality());
    assert_eq!(expired.terminate(0, at), Err(SessionError::StaleRevision));
    assert_eq!(
        expired.terminate(1, at),
        Err(SessionError::Inactive(ReasonCode::SessionExpired))
    );
    assert_denied(
        expired
            .reserve(&read("earlier"), 1, Timestamp(at.0 - 1))
            .unwrap(),
        ReasonCode::SessionExpired,
    );
    assert_eq!(expired.snapshot().unwrap(), after_expiry);

    let session = start(READ);
    session.reserve(&read("first"), 0, Timestamp(20)).unwrap();
    assert_eq!(
        session.terminate(1, Timestamp(19)),
        Err(SessionError::Inactive(
            ReasonCode::EvaluationTimeBeforeState
        ))
    );
    assert_eq!(
        session.terminate(0, Timestamp(20)),
        Err(SessionError::StaleRevision)
    );
    assert_denied(
        session.reserve(&read("other"), 1, Timestamp(19)).unwrap(),
        ReasonCode::EvaluationTimeBeforeState,
    );
    let terminated = session.terminate(1, Timestamp(20)).unwrap();
    assert_eq!(terminated.revision(), 2);
    assert_eq!(terminated.terminated_at(), Some(Timestamp(20)));
    assert_denied(
        session.reserve(&read("second"), 2, Timestamp(21)).unwrap(),
        ReasonCode::SessionTerminated,
    );
    assert_eq!(session.snapshot().unwrap(), terminated);
}

#[test]
fn concurrent_reservations_with_retries_cannot_overspend() {
    const THREADS: usize = 16;
    let session = start(READ);
    let start = Barrier::new(THREADS);
    let reserved = thread::scope(|scope| {
        let workers: Vec<_> = (0..THREADS)
            .map(|worker| {
                let session = &session;
                let start = &start;
                scope.spawn(move || {
                    let request = read(&format!("worker-{worker}"));
                    let mut revision = session.snapshot().unwrap().revision();
                    start.wait();
                    loop {
                        match session.reserve(&request, revision, Timestamp(11)) {
                            Ok(ReservationOutcome::Reserved(reservation)) => {
                                return Some(reservation.session_revision);
                            }
                            Ok(outcome) => {
                                assert_denied(outcome, ReasonCode::BudgetExhausted);
                                return None;
                            }
                            Err(SessionError::StaleRevision) => {
                                revision = session.snapshot().unwrap().revision()
                            }
                            unexpected => panic!("unexpected reservation result: {unexpected:?}"),
                        }
                    }
                })
            })
            .collect();
        let mut reserved: Vec<_> = workers
            .into_iter()
            .filter_map(|worker| worker.join().unwrap())
            .collect();
        reserved.sort_unstable();
        reserved
    });
    assert_eq!(reserved, [1, 2]);
    let state = session.snapshot().unwrap();
    assert_eq!(state.reserved_dispatches(), 2);
    assert_eq!(state.revision(), 2);
}

#[test]
fn successful_reservations_raise_confidentiality_and_block_lower_clearance() {
    let source = format!("{READ}\ninformation_flow:\n  destinations:\n    team: internal\n");
    let session = start(&source);
    let mut intake = read("intake");
    intake.flow = DataFlow::Local {
        classification: Classification::Confidential,
    };
    session.reserve(&intake, 0, Timestamp(10)).unwrap();
    let before = session.snapshot().unwrap();
    assert_eq!(before.confidentiality(), Classification::Confidential);

    let mut egress = read("egress");
    egress.flow = DataFlow::Transfer {
        classification: Classification::Public,
        destination: "team".parse().unwrap(),
    };
    assert_denied(
        session
            .reserve(&egress, before.revision(), Timestamp(11))
            .unwrap(),
        ReasonCode::InsufficientClearance,
    );
    assert_eq!(session.snapshot().unwrap(), before);

    session
        .reserve(&read("local-public"), before.revision(), Timestamp(12))
        .unwrap();
    assert_eq!(
        session.snapshot().unwrap().confidentiality(),
        Classification::Confidential
    );
}

#[test]
fn pending_approval_is_neither_a_reservation_nor_a_state_change() {
    let source = UPDATE.replace(
        "denials: []",
        "  - {server: project-fs, tool: read_text_file, action: read, resource: notes/overview.txt}\ndenials: []",
    ).replace("max_dispatches: 1", "max_dispatches: 2");
    let session = start(&source);
    let mut request = read("update");
    request.selector.tool = "edit_file".parse().unwrap();
    request.selector.action = "update".parse().unwrap();
    let before = session.snapshot().unwrap();
    let challenge = |revision| {
        let outcome = session.reserve(&request, revision, Timestamp(10)).unwrap();
        let ReservationOutcome::Rejected(decision) = outcome else {
            panic!("pending approval cannot reserve");
        };
        assert_eq!(decision.verdict(), Verdict::ApprovalRequired);
        decision.challenge().unwrap().clone()
    };
    let first = challenge(0);
    assert_eq!(challenge(0), first);
    assert_eq!(session.snapshot().unwrap(), before);
    session.reserve(&read("read"), 0, Timestamp(10)).unwrap();
    assert_eq!(
        session.reserve(&request, 0, Timestamp(10)),
        Err(SessionError::StaleRevision)
    );
    let later = challenge(1);
    assert_eq!(later.session_revision, 1);
    assert_ne!(first, later);
    assert_eq!(session.snapshot().unwrap().reserved_dispatches(), 1);
}
