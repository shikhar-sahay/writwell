use writwell_contract::{ReasonCode, RuleRef, SessionSnapshot, Verdict, compile, evaluate};
use writwell_core::{Classification, DataFlow, Request, Selector, Timestamp};

const READ: &str = include_str!("../../../contracts/examples/local-read.yaml");
const UPDATE: &str = include_str!("../../../contracts/examples/approved-update.yaml");

fn request(tool: &str, action: &str) -> Request {
    Request {
        id: "request-1".parse().unwrap(),
        selector: Selector {
            server: "project-fs".parse().unwrap(),
            tool: tool.parse().unwrap(),
            action: action.parse().unwrap(),
            resource: "notes/overview.txt".parse().unwrap(),
        },
        flow: DataFlow::Local {
            classification: Classification::Public,
        },
    }
}

#[test]
fn requires_exact_match_across_each_dimension() {
    let contract = compile(READ.as_bytes()).unwrap();
    let state =
        SessionSnapshot::initial(&contract, "review-1".parse().unwrap(), Timestamp(10)).unwrap();
    let request = request("read_text_file", "read");
    let exact = evaluate(&contract, &state, &request, Timestamp(10));
    assert_eq!(exact.verdict(), Verdict::Allow);
    assert_eq!(exact.reason(), ReasonCode::PermissionMatched);
    let selector = &request.selector;
    let unauthorized = [
        Selector {
            server: "untrusted-fs".parse().unwrap(),
            ..selector.clone()
        },
        Selector {
            tool: "read_file".parse().unwrap(),
            ..selector.clone()
        },
        Selector {
            action: "write".parse().unwrap(),
            ..selector.clone()
        },
        Selector {
            resource: "notes/other.txt".parse().unwrap(),
            ..selector.clone()
        },
        Selector {
            resource: "Notes/overview.txt".parse().unwrap(),
            ..selector.clone()
        },
    ];
    for selector in unauthorized {
        let unauthorized = Request {
            selector,
            ..request.clone()
        };
        let denied = evaluate(&contract, &state, &unauthorized, Timestamp(10));
        assert_eq!(denied.verdict(), Verdict::Deny, "{unauthorized:?}");
        assert_eq!(denied.reason(), ReasonCode::DefaultDeny, "{unauthorized:?}");
    }
}

#[test]
fn explicit_deny_overrides_permission_and_approval() {
    let both = UPDATE.replace(
        "denials: []",
        "denials: [{server: project-fs, tool: edit_file, action: update, resource: notes/overview.txt}]",
    );
    let contract = compile(both.as_bytes()).unwrap();
    let state =
        SessionSnapshot::initial(&contract, "update-1".parse().unwrap(), Timestamp(10)).unwrap();
    let decision = evaluate(
        &contract,
        &state,
        &request("edit_file", "update"),
        Timestamp(11),
    );
    assert_eq!(decision.verdict(), Verdict::Deny);
    assert_eq!(decision.reason(), ReasonCode::ExplicitDeny);
    assert_eq!(decision.challenge(), None);
}

#[test]
fn approval_challenge_binds_all_context_and_is_deterministic() {
    let contract = compile(UPDATE.as_bytes()).unwrap();
    let state =
        SessionSnapshot::initial(&contract, "update-1".parse().unwrap(), Timestamp(10)).unwrap();
    let request = request("edit_file", "update");
    let decision = evaluate(&contract, &state, &request, Timestamp(20));
    assert_eq!(decision.verdict(), Verdict::ApprovalRequired);
    assert_eq!(decision.reason(), ReasonCode::ApprovalRequired);
    assert_eq!(
        evaluate(&contract, &state, &request, Timestamp(20)),
        decision
    );
    let challenge = decision.challenge().unwrap();
    assert_eq!(challenge.contract_digest, contract.digest());
    assert_eq!(challenge.session_id.to_string(), "update-1");
    assert_eq!(challenge.request, request);
    assert_eq!(
        challenge.rule,
        RuleRef::Approval {
            selector: request.selector.clone()
        }
    );
    assert_eq!(challenge.session_revision, state.revision());
    assert_eq!(challenge.expires_at, Timestamp(320));

    let later = evaluate(&contract, &state, &request, Timestamp(3_600));
    assert_eq!(later.challenge().unwrap().expires_at, Timestamp(3_610));

    let different_request = Request {
        id: "request-2".parse().unwrap(),
        ..request.clone()
    };
    let other = evaluate(&contract, &state, &different_request, Timestamp(20));
    assert_ne!(other.challenge().unwrap(), challenge);

    let different_session =
        SessionSnapshot::initial(&contract, "update-2".parse().unwrap(), Timestamp(10)).unwrap();
    let other = evaluate(&contract, &different_session, &request, Timestamp(20));
    assert_ne!(other.challenge().unwrap(), challenge);
}

#[test]
fn rejects_wrong_contract_expiration_and_time_rollback() {
    let contract = compile(READ.as_bytes()).unwrap();
    let other = compile(READ.replace("revision: 1", "revision: 2").as_bytes()).unwrap();
    let state =
        SessionSnapshot::initial(&contract, "review-1".parse().unwrap(), Timestamp(10)).unwrap();
    let request = request("read_text_file", "read");
    for (policy, at, reason) in [
        (&other, 10, ReasonCode::ContractMismatch),
        (&contract, 9, ReasonCode::EvaluationTimeBeforeState),
        (&contract, 3610, ReasonCode::SessionExpired),
    ] {
        let decision = evaluate(policy, &state, &request, Timestamp(at));
        assert_eq!(decision.verdict(), Verdict::Deny);
        assert_eq!(decision.reason(), reason);
    }
}

#[test]
fn rejects_prohibited_or_unregistered_transfers_before_approval() {
    let source = UPDATE.replace(
        "    review-note: confidential",
        "    review-note: restricted\n    public-inbox: public",
    );
    let contract = compile(source.as_bytes()).unwrap();
    let state =
        SessionSnapshot::initial(&contract, "update-1".parse().unwrap(), Timestamp(10)).unwrap();
    let mut request = request("edit_file", "update");

    for (destination, classification, reason) in [
        (
            "unknown",
            Classification::Public,
            ReasonCode::UnknownDestination,
        ),
        (
            "public-inbox",
            Classification::Internal,
            ReasonCode::InsufficientClearance,
        ),
        (
            "review-note",
            Classification::Confidential,
            ReasonCode::ProhibitedTransfer,
        ),
        (
            "review-note",
            Classification::Restricted,
            ReasonCode::ProhibitedTransfer,
        ),
        (
            "review-note",
            Classification::Internal,
            ReasonCode::ApprovalRequired,
        ),
    ] {
        request.flow = DataFlow::Transfer {
            classification,
            destination: destination.parse().unwrap(),
        };
        let decision = evaluate(&contract, &state, &request, Timestamp(10));
        assert_eq!(decision.reason(), reason);
        assert_eq!(
            decision.challenge().is_some(),
            reason == ReasonCode::ApprovalRequired
        );
    }
}

#[test]
fn challenge_binds_flow_metadata_and_handles_maximum_timestamp() {
    let contract = compile(UPDATE.as_bytes()).unwrap();
    let near_limit = Timestamp(u64::MAX - 3_600);
    let session =
        SessionSnapshot::initial(&contract, "near-limit".parse().unwrap(), near_limit).unwrap();
    let at = Timestamp(u64::MAX - 1);
    let mut request = request("edit_file", "update");
    let local = evaluate(&contract, &session, &request, at);
    assert_eq!(local.challenge().unwrap().expires_at, Timestamp(u64::MAX));

    request.flow = DataFlow::Transfer {
        classification: Classification::Internal,
        destination: "review-note".parse().unwrap(),
    };
    let transfer = evaluate(&contract, &session, &request, at);
    assert_ne!(local.challenge().unwrap(), transfer.challenge().unwrap());
    assert_eq!(transfer.challenge().unwrap().request, request);
    assert_eq!(
        evaluate(&contract, &session, &request, Timestamp(u64::MAX)).reason(),
        ReasonCode::SessionExpired
    );
}
