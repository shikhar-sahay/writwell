use writwell_contract::{ReasonCode, Verdict, WorkflowState};
use writwell_core::{Classification, DataFlow, Request, Selector, Timestamp};
use writwell_evidence::{
    Activation, Authorization, Bytes, Capture, Chain, Context, Disposition, Event, Execution,
    PolicyState, RequestEvidence, SEMANTICS_VERSION, Signer, canonical, hash,
};

#[test]
fn signed_workflow_history_rejects_invalid_lifecycle_accounting_and_attempts() {
    let at = Timestamp(1);
    let signer = Signer::from_seed(&[42; 32]);
    let mut chain = Chain::new(
        Bytes([1; 32]),
        Context {
            session: "session".parse().unwrap(),
            contract: Bytes([2; 32]),
            configuration: Bytes([3; 32]),
            semantics: SEMANTICS_VERSION,
        },
        signer.public(),
    )
    .unwrap();
    let append = |chain: &mut Chain, event| chain.accept(&signer.issue(chain, at, event).unwrap());
    let initial = PolicyState {
        created_at: at,
        expires_at: Timestamp(10),
        as_of: at,
        revision: 0,
        consumed: 0,
        budget: 1,
        confidentiality: Classification::Public,
        terminated_at: None,
    };
    let identity = Bytes([4; 32]);
    let lifecycle = |identity, status, revision, state| Event::WorkflowV1 {
        identity,
        status,
        revision,
        state,
    };
    append(
        &mut chain,
        Event::Activation {
            activation: Activation::WorkflowSessionV1,
            capture: Capture::AuthorizationMetadata,
            state: initial,
        },
    )
    .unwrap();
    assert!(
        append(
            &mut chain,
            lifecycle(identity, WorkflowState::Active, 0, initial)
        )
        .is_err()
    );
    append(
        &mut chain,
        lifecycle(identity, WorkflowState::Configured, 0, initial),
    )
    .unwrap();
    append(
        &mut chain,
        lifecycle(identity, WorkflowState::Created, 1, initial),
    )
    .unwrap();
    assert!(
        append(
            &mut chain,
            lifecycle(Bytes([5; 32]), WorkflowState::Active, 2, initial)
        )
        .is_err()
    );
    append(
        &mut chain,
        lifecycle(identity, WorkflowState::Active, 2, initial),
    )
    .unwrap();

    let request = Request {
        id: "read".parse().unwrap(),
        selector: Selector {
            server: "vault".parse().unwrap(),
            tool: "read".parse().unwrap(),
            action: "read".parse().unwrap(),
            resource: "synthetic.txt".parse().unwrap(),
        },
        flow: DataFlow::Local {
            classification: Classification::Confidential,
        },
    };
    let commitment = Bytes([6; 32]);
    let authorization = |after, verdict| {
        Event::Authorization(Box::new(Authorization {
            request: RequestEvidence {
                id: request.id.clone(),
                commitment,
                server: request.selector.server.clone(),
                tool: request.selector.tool.clone(),
                action: request.selector.action.clone(),
                schema: Bytes([7; 32]),
                metadata: Some(request.clone()),
                resource_commitment: hash(
                    "writwell.evidence.resource.v1",
                    &canonical(&request.selector.resource).unwrap(),
                ),
            },
            verdict,
            reason: ReasonCode::PermissionMatched,
            disposition: Disposition::Reserved,
            before: initial,
            after,
            approval: None,
            reservation: Some(request.id.clone()),
        }))
    };
    let reserved = PolicyState {
        revision: 1,
        consumed: 1,
        confidentiality: Classification::Confidential,
        ..initial
    };
    assert!(
        append(
            &mut chain,
            authorization(
                PolicyState {
                    consumed: 0,
                    ..reserved
                },
                Verdict::Allow
            )
        )
        .is_err()
    );
    assert!(
        append(
            &mut chain,
            authorization(
                PolicyState {
                    confidentiality: Classification::Public,
                    ..reserved
                },
                Verdict::Allow
            )
        )
        .is_err()
    );
    assert!(
        append(
            &mut chain,
            authorization(reserved, Verdict::ApprovalRequired)
        )
        .is_err()
    );
    append(&mut chain, authorization(reserved, Verdict::Allow)).unwrap();
    append(
        &mut chain,
        lifecycle(identity, WorkflowState::Terminated, 3, reserved),
    )
    .unwrap();
    assert!(
        append(
            &mut chain,
            Event::Execution {
                request: request.id.clone(),
                commitment,
                revision: 1,
                state: Execution::Attempted,
            }
        )
        .is_err()
    );
    append(
        &mut chain,
        Event::Execution {
            request: request.id,
            commitment,
            revision: 1,
            state: Execution::RecoveredUnknown,
        },
    )
    .unwrap();
    assert_eq!(
        chain.workflow(),
        Some((identity, WorkflowState::Terminated, 3, at))
    );
}
