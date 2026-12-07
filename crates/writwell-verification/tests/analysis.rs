use writwell_contract::{ReasonCode, Verdict, compile};
use writwell_core::{Classification, Timestamp};
use writwell_evidence::{
    Activation, Authorization, Bundle, Bytes, Capture, Chain, Context, Disposition, Event,
    PolicyState, RequestEvidence, SEMANTICS_VERSION, Signer, canonical, hash,
};
use writwell_verification::{
    model::{Bounds, Model, Scenario},
    replay::{Mode, Status as ReplayStatus, analyze},
    search::{Status, check, reproduce},
};

const CONTRACT: &str = include_str!("../../../integration/mcp/fixtures/contract.yaml");

fn simulation(contract: &str, property: serde_json::Value) -> Scenario {
    serde_json::from_value(serde_json::json!({
        "version": 1,
        "contract": contract,
        "session": "finite",
        "times": [1, 3, 20, 10000],
        "approval_seconds": 5,
        "bounds": {"depth": 5, "states": 6000, "transitions": 60000},
        "requests": [
            {"request": {"id": "x", "selector": {"server":"fixture","tool":"write_file","action":"write","resource":"allowed.txt"},
                "flow":{"kind":"local","classification":"confidential"}}, "payload":1},
            {"request": {"id": "y", "selector": {"server":"fixture","tool":"write_file","action":"write","resource":"approval.txt"},
                "flow":{"kind":"local","classification":"confidential"}}, "payload":2},
            {"request": {"id": "y", "selector": {"server":"fixture","tool":"write_file","action":"write","resource":"approval.txt"},
                "flow":{"kind":"local","classification":"confidential"}}, "payload":3}
        ],
        "invariants":[{"kind":"approval_binding"},{"kind":"single_use_approval"},{"kind":"budget_safety"},
            {"kind":"duplicate_protection"},{"kind":"authorization_safety"},property]
    })).unwrap()
}

#[test]
fn genuine_policy_mismatch_is_shortest_and_reproduces() {
    let scenario = simulation(
        CONTRACT,
        serde_json::json!({"kind":"never_authorize_resource","resource":"allowed.txt"}),
    );
    let model = Model::new(scenario).unwrap();
    let found = check(&model, model.bounds()).unwrap();
    assert_eq!(found.status, Status::CounterexampleFound);
    let artifact = found.counterexample.unwrap();
    assert_eq!(artifact.trace.steps.len(), 1);
    assert_eq!(
        artifact.trace.steps[0].observation.verdict,
        Some(Verdict::Allow)
    );
    assert_eq!(artifact.trace.steps[0].state.policy.consumed, 1);
    assert_eq!(
        artifact.trace.steps[0].state.policy.confidentiality,
        Classification::Confidential
    );
    assert_eq!(
        check(&model, model.bounds())
            .unwrap()
            .counterexample
            .unwrap(),
        artifact
    );
    assert_eq!(reproduce(&canonical(&artifact).unwrap()).unwrap(), artifact);
    let mut modified = artifact;
    modified.trace.steps[0].state.policy.consumed = 0;
    assert!(reproduce(&canonical(&modified).unwrap()).is_err());
}

#[test]
fn bounded_approval_model_and_resource_limits_are_distinct() {
    let model = Model::new(simulation(
        CONTRACT,
        serde_json::json!({
            "kind":"never_authorize_resource","resource":"denied.txt"
        }),
    ))
    .unwrap();
    let scoped = check(&model, model.bounds()).unwrap();
    assert_eq!(scoped.status, Status::NoCounterexampleWithinBounds);
    assert!(scoped.explored_states > 10);
    assert!(scoped.explored_transitions > scoped.reached_states);
    for (bounds, reason) in [
        (
            Bounds {
                states: 1,
                ..model.bounds()
            },
            "state_limit",
        ),
        (
            Bounds {
                transitions: 1,
                ..model.bounds()
            },
            "transition_limit",
        ),
    ] {
        let limited = check(&model, bounds).unwrap();
        assert_eq!(limited.status, Status::InconclusiveResourceLimit);
        assert_eq!(limited.termination, reason);
    }
    let zero_depth = check(
        &model,
        Bounds {
            depth: 0,
            ..model.bounds()
        },
    )
    .unwrap();
    assert_eq!(zero_depth.status, Status::NoCounterexampleWithinBounds);
    assert_eq!(zero_depth.explored_transitions, 0);
    assert!(
        check(
            &model,
            Bounds {
                states: u32::MAX,
                ..model.bounds()
            }
        )
        .is_err()
    );
}

#[test]
fn strict_scenario_rejects_unsupported_fields_versions_and_time() {
    let mut scenario = simulation(
        CONTRACT,
        serde_json::json!({"kind":"never_authorize_resource","resource":"denied.txt"}),
    );
    let mut value = serde_json::to_value(&scenario).unwrap();
    value["invariants"][0]["script"] = serde_json::json!("arbitrary text");
    assert!(Model::parse(&canonical(&value).unwrap()).is_err());
    scenario.times[1] = scenario.times[0];
    assert!(Model::new(scenario.clone()).is_err());
    scenario.version = 2;
    assert!(Model::new(scenario).is_err());
}

fn trace(redacted: bool, recorded_reason: ReasonCode) -> (Bundle, Signer) {
    let contract = compile(CONTRACT.as_bytes()).unwrap();
    let context = Context {
        session: "trace".parse().unwrap(),
        contract: contract.digest().to_string().parse().unwrap(),
        configuration: Bytes([7; 32]),
        semantics: SEMANTICS_VERSION,
    };
    let signer = Signer::from_seed(&[34; 32]);
    let mut chain = Chain::new(Bytes([59; 32]), context, signer.public()).unwrap();
    let initial = writwell_contract::SessionSnapshot::initial(
        &contract,
        "trace".parse().unwrap(),
        Timestamp(1),
    )
    .unwrap();
    let before = PolicyState {
        created_at: Timestamp(1),
        expires_at: initial.expires_at(),
        as_of: Timestamp(1),
        consumed: 0,
        budget: 1,
        revision: 0,
        confidentiality: Classification::Public,
        terminated_at: None,
    };
    let activation = signer
        .issue(
            &chain,
            Timestamp(1),
            Event::Activation {
                activation: Activation::SessionCreated,
                capture: Capture::AuthorizationMetadata,
                state: before,
            },
        )
        .unwrap();
    chain.accept(&activation).unwrap();
    let op = simulation(CONTRACT, serde_json::json!({"kind":"authorization_safety"}))
        .requests
        .remove(0)
        .request;
    let id = op.id.clone();
    let request = RequestEvidence {
        commitment: Bytes([4; 32]),
        id: id.clone(),
        server: op.selector.server.clone(),
        action: op.selector.action.clone(),
        tool: op.selector.tool.clone(),
        schema: Bytes([6; 32]),
        resource_commitment: hash(
            "writwell.evidence.resource.v1",
            &canonical(&op.selector.resource).unwrap(),
        ),
        metadata: (!redacted).then_some(op),
    };
    let appended = signer
        .issue(
            &chain,
            Timestamp(1),
            Event::Authorization(Box::new(Authorization {
                request,
                verdict: Verdict::Allow,
                reason: recorded_reason,
                disposition: Disposition::Reserved,
                before,
                after: PolicyState {
                    consumed: 1,
                    revision: 1,
                    confidentiality: Classification::Confidential,
                    ..before
                },
                approval: None,
                reservation: Some(id),
            })),
        )
        .unwrap();
    (
        Bundle::from_receipts(signer.public(), vec![activation, appended]).unwrap(),
        signer,
    )
}

#[test]
fn baseline_reports_signed_mismatch_and_redaction_without_guessing() {
    let policy = compile(CONTRACT.as_bytes()).unwrap();
    for (redacted, reason, status) in [
        (false, ReasonCode::PermissionMatched, ReplayStatus::Matched),
        (
            true,
            ReasonCode::PermissionMatched,
            ReplayStatus::Inconclusive,
        ),
        (false, ReasonCode::DefaultDeny, ReplayStatus::Mismatch),
    ] {
        let (bundle, signer) = trace(redacted, reason);
        assert_eq!(
            analyze(&bundle, &signer.public(), None, &policy, Mode::Baseline)
                .unwrap()
                .status,
            status
        );
    }
    let alternative = compile(CONTRACT.replace("Exercise the", "Support the").as_bytes()).unwrap();
    let (bundle, signer) = trace(false, ReasonCode::PermissionMatched);
    assert_eq!(
        analyze(
            &bundle,
            &signer.public(),
            None,
            &alternative,
            Mode::Baseline
        )
        .unwrap()
        .status,
        ReplayStatus::Inconclusive
    );
}

#[test]
fn alternative_comparisons_preserve_duplicate_and_conflicting_request_identity() {
    let (bundle, signer) = trace(false, ReasonCode::PermissionMatched);
    let mut chain = Chain::new(
        bundle.manifest.chain,
        bundle.manifest.context.clone(),
        signer.public(),
    )
    .unwrap();
    let mut receipts = bundle.receipts;
    for receipt in &receipts {
        chain.accept(receipt).unwrap();
    }
    let Event::Authorization(original) = &receipts[1].event else {
        panic!("request evidence required");
    };
    let mut retry = original.clone();
    retry.before = retry.after;
    retry.reason = ReasonCode::BudgetExhausted;
    retry.verdict = Verdict::Deny;
    retry.disposition = Disposition::Denied;
    retry.reservation = None;
    let first = signer
        .issue(&chain, Timestamp(1), Event::Authorization(retry.clone()))
        .unwrap();
    chain.accept(&first).unwrap();
    receipts.push(first);
    retry.disposition = Disposition::ConflictingIdentity;
    retry.request.commitment = Bytes([180; 32]);
    receipts.push(
        signer
            .issue(&chain, Timestamp(1), Event::Authorization(retry))
            .unwrap(),
    );
    let bundle = Bundle::from_receipts(signer.public(), receipts).unwrap();
    let alternative = compile(
        CONTRACT
            .replace("max_dispatches: 1", "max_dispatches: 2")
            .as_bytes(),
    )
    .unwrap();
    for mode in [Mode::Independent, Mode::Sequential] {
        let report = analyze(&bundle, &signer.public(), None, &alternative, mode).unwrap();
        assert_eq!(report.status, ReplayStatus::Compared);
        let duplicate = report.comparisons[1].recomputed.unwrap();
        assert_eq!(duplicate.verdict, Verdict::Allow);
        assert_eq!(duplicate.disposition, Disposition::Duplicate);
        assert_eq!(duplicate.consumed, 1);
        assert_eq!(
            report.comparisons[2].recomputed.unwrap().disposition,
            Disposition::ConflictingIdentity
        );
    }
}

#[test]
fn replay_rejects_a_signed_attempt_after_termination() {
    use writwell_evidence::{Execution, SessionChange};
    let policy = compile(CONTRACT.as_bytes()).unwrap();
    let (bundle, signer) = trace(false, ReasonCode::PermissionMatched);
    let mut chain = Chain::new(
        bundle.manifest.chain,
        bundle.manifest.context.clone(),
        signer.public(),
    )
    .unwrap();
    let mut receipts = bundle.receipts;
    for receipt in &receipts {
        chain.accept(receipt).unwrap();
    }
    let Event::Authorization(original) = &receipts[1].event else {
        panic!("request evidence required");
    };
    let id = original.request.id.clone();
    let commitment = original.request.commitment;
    let stopped = signer
        .issue(
            &chain,
            Timestamp(2),
            Event::Session {
                change: SessionChange::Terminated,
                state: PolicyState {
                    as_of: Timestamp(2),
                    terminated_at: Some(Timestamp(2)),
                    revision: 2,
                    ..original.after
                },
            },
        )
        .unwrap();
    chain.accept(&stopped).unwrap();
    receipts.push(stopped);
    receipts.push(
        signer
            .issue(
                &chain,
                Timestamp(2),
                Event::Execution {
                    request: id,
                    commitment,
                    revision: 1,
                    state: Execution::Attempted,
                },
            )
            .unwrap(),
    );
    let bundle = Bundle::from_receipts(signer.public(), receipts).unwrap();
    let report = analyze(&bundle, &signer.public(), None, &policy, Mode::Baseline).unwrap();
    assert_eq!(report.status, ReplayStatus::Inconclusive);
    assert_eq!(report.finding_sequence, Some(4));
}
