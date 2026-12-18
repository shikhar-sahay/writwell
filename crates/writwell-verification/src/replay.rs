use serde::Serialize;
use std::collections::BTreeMap;
use writwell_contract::{
    CompiledContract, ReasonCode, SessionCheckpoint, SessionSnapshot, Verdict, WorkflowState,
    evaluate, reservation_counters,
};
use writwell_core::{Request, RequestId, SessionId, Timestamp};
use writwell_evidence::{
    Activation, ApprovalChange, Authorization, Bundle, Bytes, Capture, Checkpoint, Coverage,
    Disposition, Event, Execution, PolicyState, SEMANTICS_VERSION, SessionChange, TrustedKey,
    verify,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Baseline,
    Independent,
    Sequential,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Matched,
    Compared,
    Mismatch,
    Inconclusive,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Finding {
    MissingAuthorizationMetadata,
    PreEvidenceHistory,
    UnsupportedSemantics,
    OriginalContractMismatch,
    InsufficientCheckpointCoverage,
    InconsistentTransition,
    DecisionMismatch,
    MissingPolicyState,
    IncompatibleSnapshot,
}

#[derive(Clone, Copy, Serialize)]
pub struct DecisionView {
    pub verdict: Verdict,
    pub reason: ReasonCode,
    pub disposition: Disposition,
    pub consumed: u32,
    pub budget: u32,
    pub confidentiality: writwell_core::Classification,
}

#[derive(Serialize)]
pub struct Comparison {
    pub sequence: u64,
    pub request: RequestId,
    pub commitment: Bytes<32>,
    pub original: DecisionView,
    pub recomputed: Option<DecisionView>,
    pub recorded_execution: Option<Execution>,
    pub alternative_execution: Option<&'static str>,
    pub context: &'static str,
    pub material_difference: bool,
}

#[derive(Serialize)]
pub struct Report {
    pub status: Status,
    pub mode: Mode,
    pub verified_coverage: Coverage,
    pub chain: Bytes<32>,
    pub configuration: Bytes<32>,
    pub original_contract: Bytes<32>,
    pub evaluated_contract: String,
    pub first_divergence: Option<u64>,
    pub finding: Option<Finding>,
    pub finding_sequence: Option<u64>,
    pub comparisons: Vec<Comparison>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workflow: Option<WorkflowReplay>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub management: Option<ManagementReplay>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contexts: Option<crate::context_replay::Analysis>,

    pub assumptions: &'static str,
}

#[derive(Serialize)]
pub struct ManagementReplay {
    pub bound: Option<Bytes<32>>,
    pub final_default: Option<Bytes<32>>,
    pub revision: u64,
    pub fixed_administrative_denials: Vec<u64>,
}

#[derive(Serialize)]
pub struct WorkflowReplay {
    pub identity: Bytes<32>,
    pub final_status: WorkflowState,
    pub revision: u64,
    pub fixed_lifecycle_denials: Vec<u64>,
}

#[derive(Clone, Copy)]
struct Grant {
    commitment: Bytes<32>,
    expires_at: Timestamp,
    state: ApprovalChange,
}

#[derive(Clone, Copy)]
struct RecordedExecution {
    commitment: Bytes<32>,
    revision: u64,
    outcome: Option<Execution>,
}

#[derive(Default)]
struct Trace {
    presigned_approval_event: Option<(RequestId, ApprovalChange)>,
    grants: BTreeMap<RequestId, Grant>,
    requests: BTreeMap<Bytes<32>, RequestId>,
    requests_by_id: BTreeMap<RequestId, Bytes<32>>,
    reservations: BTreeMap<RequestId, RecordedExecution>,
}

impl Trace {
    fn approval(
        &mut self,
        id: &RequestId,
        commitment: Bytes<32>,
        expires_at: Timestamp,
        change: ApprovalChange,
        at: Timestamp,
    ) -> Option<()> {
        let previous = self.grants.get(id);
        if previous
            .is_some_and(|grant| grant.expires_at != expires_at || grant.commitment != commitment)
        {
            return None;
        }
        let valid = match (previous.map(|grant| grant.state), change) {
            (None, ApprovalChange::Pending)
            | (Some(ApprovalChange::Pending), ApprovalChange::Approved | ApprovalChange::Denied)
            | (
                Some(ApprovalChange::Approved),
                ApprovalChange::Revoked | ApprovalChange::Consumed,
            ) => at < expires_at,
            (Some(ApprovalChange::Pending | ApprovalChange::Approved), ApprovalChange::Expired) => {
                true
            }
            _ => false,
        };
        if !valid || self.presigned_approval_event.is_some() {
            return None;
        }
        if matches!(change, ApprovalChange::Pending | ApprovalChange::Consumed) {
            self.presigned_approval_event = Some((id.clone(), change));
        }
        self.grants.insert(
            id.clone(),
            Grant {
                commitment,
                expires_at,
                state: change,
            },
        );
        Some(())
    }

    fn authorization(&mut self, event: &Authorization, at: Timestamp) -> Option<()> {
        let commitment = event.request.commitment;
        let id = &event.request.id;
        let existing = self.requests.get(&commitment);
        let conflict = self
            .requests_by_id
            .get(id)
            .is_some_and(|bound| *bound != commitment);
        let grant = event.approval.as_ref().and_then(|id| self.grants.get(id));
        let supplied_approval = self.presigned_approval_event.take();
        let expected = match (conflict, event.verdict, existing) {
            (true, _, _) => Disposition::ConflictingIdentity,
            (false, Verdict::Deny, _) => Disposition::Denied,
            (false, Verdict::Allow, Some(_)) => Disposition::Duplicate,
            (false, Verdict::Allow, None) => Disposition::Reserved,
            (false, Verdict::ApprovalRequired, _) => match grant.map(|grant| grant.state) {
                Some(ApprovalChange::Pending) => Disposition::Pending,
                Some(ApprovalChange::Consumed)
                    if supplied_approval
                        .as_ref()
                        .is_some_and(|(_, change)| *change == ApprovalChange::Consumed) =>
                {
                    Disposition::Reserved
                }
                _ => Disposition::ApprovalUnavailable,
            },
        };
        if event.disposition != expected || event.before.as_of != at || event.after.as_of != at {
            return None;
        }
        let expected_approval_event = match (expected, existing, event.verdict) {
            (Disposition::Pending, None, _) => Some((id.clone(), ApprovalChange::Pending)),
            (Disposition::Reserved, _, Verdict::ApprovalRequired) => {
                Some((existing?.clone(), ApprovalChange::Consumed))
            }
            _ => None,
        };
        if supplied_approval != expected_approval_event {
            return None;
        }
        if let Some(grant) = grant {
            if grant.commitment != commitment
                || grant.expires_at <= at
                || event.approval.as_ref() != Some(existing.unwrap_or(id))
            {
                return None;
            }
        } else if event.approval.is_some() || expected == Disposition::Pending {
            return None;
        }
        if expected == Disposition::ApprovalUnavailable && existing.is_none() {
            return None;
        }
        if expected == Disposition::Reserved {
            let reservation = event.reservation.as_ref()?;
            if reservation != existing.unwrap_or(id) {
                return None;
            }
            let mut updated = event.before;
            if let Some(metadata) = &event.request.metadata {
                updated = reserved(updated, metadata)?;
            } else {
                updated.consumed = updated.consumed.checked_add(1)?;
                updated.revision = updated.revision.checked_add(1)?;
                updated.confidentiality = event.after.confidentiality;
            }
            if updated != event.after
                || event.after.consumed > event.after.budget
                || event.after.confidentiality < event.before.confidentiality
                || self
                    .reservations
                    .insert(
                        reservation.clone(),
                        RecordedExecution {
                            commitment,
                            revision: event.after.revision,
                            outcome: None,
                        },
                    )
                    .is_some()
            {
                return None;
            }
        } else if event.reservation.is_some() || event.before != event.after {
            return None;
        }
        if !conflict && existing.is_none() {
            self.requests.insert(commitment, id.clone());
            self.requests_by_id.insert(id.clone(), commitment);
        }
        Some(())
    }

    fn execution(
        &mut self,
        id: &RequestId,
        commitment: Bytes<32>,
        revision: u64,
        state: Execution,
        policy: PolicyState,
    ) -> Option<()> {
        let record = self.reservations.get_mut(id)?;
        if record.commitment != commitment || record.revision != revision {
            return None;
        }
        let valid = match state {
            Execution::Attempted => {
                record.outcome.is_none()
                    && revision == policy.revision
                    && policy.terminated_at.is_none()
                    && policy.as_of < policy.expires_at
            }
            Execution::StoppedBeforeSend => record.outcome.is_none(),
            Execution::RecoveredUnknown => {
                record.outcome.is_none() || record.outcome == Some(Execution::Attempted)
            }
            _ => record.outcome == Some(Execution::Attempted),
        };
        if !valid {
            return None;
        }
        record.outcome = Some(state);
        Some(())
    }
}

pub fn analyze(
    bundle: &Bundle,
    trusted: &TrustedKey,
    anchor: Option<&Checkpoint>,
    contract: &CompiledContract,
    mode: Mode,
) -> Result<Report, writwell_evidence::Error> {
    analyze_with_policies(bundle, trusted, anchor, contract, &[], mode)
}

/// Recompute each signed context against the supplied policy with the same digest.
pub fn analyze_context_baseline(
    bundle: &Bundle,
    trusted: &TrustedKey,
    anchor: Option<&Checkpoint>,
    policies: &[CompiledContract],
) -> Result<Report, writwell_evidence::Error> {
    let [first, rest @ ..] = policies else {
        return Err(writwell_evidence::Error::Limit);
    };
    if policies.len() > writwell_evidence::contexts::MAX_SESSIONS {
        return Err(writwell_evidence::Error::Limit);
    }
    analyze_with_policies(bundle, trusted, anchor, first, rest, Mode::Baseline)
}

fn analyze_with_policies(
    bundle: &Bundle,
    trusted: &TrustedKey,
    anchor: Option<&Checkpoint>,
    contract: &CompiledContract,
    other_policies: &[CompiledContract],
    mode: Mode,
) -> Result<Report, writwell_evidence::Error> {
    let verification = verify(bundle, trusted, anchor)?;
    let incompatible = verification.management.as_ref().is_some_and(|context| {
        context.bound.is_some()
            && contract.policy().selectors().any(|selector| {
                !context.pinned_references.iter().any(|pin| {
                    pin.server == selector.server
                        && pin.tool == selector.tool
                        && pin.action == selector.action
                })
            })
    });
    let manifest = &bundle.manifest;
    let evaluated_contract = contract.digest().to_string();
    let identical_contract = evaluated_contract == manifest.context.contract.to_string();
    let mut report = Report {
        status: Status::Inconclusive,
        mode,
        verified_coverage: verification.coverage,
        chain: manifest.chain,
        configuration: manifest.context.configuration,
        original_contract: manifest.context.contract,
        evaluated_contract,
        first_divergence: None,
        finding: None,
        finding_sequence: None,
        comparisons: Vec::new(),
        workflow: None,
        contexts: None,
        management: verification.management.map(|context| ManagementReplay {
            bound: context.bound,
            final_default: context.default,
            revision: context.revision,
            fixed_administrative_denials: Vec::new(),
        }),
        assumptions: "Signed gateway policy inputs and observed labels are used as supplied. Alternative approvals are unresolved for different contracts. Hypothetical authorizations have no execution result.",
    };
    let initial = &bundle.receipts[0].event;
    if manifest.context.semantics != SEMANTICS_VERSION {
        report.finding = Some(Finding::UnsupportedSemantics);
        return Ok(report);
    }
    if verification.coverage == Coverage::ValidPrefixIncompleteCheckpoint {
        report.finding = Some(Finding::InsufficientCheckpointCoverage);
        return Ok(report);
    }
    if bundle
        .receipts
        .iter()
        .any(|receipt| matches!(receipt.event, Event::ContextV1 { .. }))
    {
        return crate::context_replay::analyze(report, bundle, trusted, contract, other_policies);
    }
    if !other_policies.is_empty() {
        report.finding = Some(Finding::UnsupportedSemantics);
        return Ok(report);
    }
    if incompatible {
        report.finding = Some(Finding::IncompatibleSnapshot);
        return Ok(report);
    }
    if mode == Mode::Baseline && !identical_contract {
        report.finding = Some(Finding::OriginalContractMismatch);
        return Ok(report);
    }
    let Event::Activation {
        activation,
        capture,
        state,
    } = initial
    else {
        return Err(writwell_evidence::Error::Context);
    };
    if *activation == Activation::MigratedFromM3 {
        report.finding = Some(Finding::PreEvidenceHistory);
        return Ok(report);
    }
    if *activation == Activation::WorkflowSessionV1 {
        report.assumptions = "Recorded workflow control transitions are fixed. Policy decisions are recomputed using the available signed metadata. Alternative grants do not transfer across contract digests. Hypothetical authorizations have no execution result.";
    }
    if report.management.is_some() {
        report.assumptions = "The verified bound snapshot, configured tool bindings and administrative restrictions stay fixed. Alternate policies use the recorded bindings. A hypothetical operation has no observed execution result.";
    }
    if *capture == Capture::EvidenceOnly {
        report.finding = Some(Finding::MissingAuthorizationMetadata);
        return Ok(report);
    }
    if let Some(configuration) = &report.management
        && configuration.bound.is_none()
        && bundle
            .receipts
            .iter()
            .any(|receipt| matches!(receipt.event, Event::Authorization(_)))
    {
        report.finding = Some(Finding::MissingPolicyState);
        return Ok(report);
    }
    let session = &manifest.context.session;
    let mut original = *state;
    if original.created_at != original.as_of
        || original.as_of != bundle.receipts[0].body.at
        || original.revision != 0
        || original.consumed != 0
        || original.terminated_at.is_some()
        || original.confidentiality != writwell_core::Classification::Public
        || (identical_contract
            && create_state(contract, session, original.created_at) != Some(original))
    {
        report.finding = Some(Finding::MissingPolicyState);
        return Ok(report);
    }
    let Some(mut alternative) = create_state(contract, session, state.created_at) else {
        report.finding = Some(Finding::MissingPolicyState);
        return Ok(report);
    };
    let mut trace = Trace::default();
    let mut alternative_records = BTreeMap::new();
    let mut alternative_ids = BTreeMap::new();
    let mut original_ids = Vec::new();
    let mut administrative_expiry = false;
    for receipt in &bundle.receipts[1..] {
        let at = receipt.body.at;
        let sequence = receipt.body.sequence;
        if !matches!(
            receipt.event,
            Event::Approval {
                change: ApprovalChange::Expired,
                ..
            }
        ) {
            administrative_expiry = false;
        }
        if let Event::Authorization(event) = &receipt.event {
            let Some(request) = &event.request.metadata else {
                report.finding = Some(Finding::MissingAuthorizationMetadata);
                report.finding_sequence = Some(sequence);
                return Ok(report);
            };
            let commitment = event.request.commitment;
            let recorded_duplicate = trace.requests.contains_key(&commitment);
            let recorded_conflict = trace
                .requests_by_id
                .get(&request.id)
                .is_some_and(|prior| *prior != commitment);
            if !same_state(original, event.before) || trace.authorization(event, at).is_none() {
                report.finding = Some(Finding::InconsistentTransition);
                report.finding_sequence = Some(sequence);
                return Ok(report);
            }
            let baseline = mode == Mode::Baseline;
            let before = match mode {
                Mode::Baseline => Some(event.before),
                Mode::Independent => project(contract, session, event.before),
                Mode::Sequential => advance(&mut alternative, at).map(|()| alternative),
            };
            let Some(before) = before else {
                report.finding = Some(Finding::MissingPolicyState);
                report.finding_sequence = Some(sequence);
                return Ok(report);
            };
            let Some(input) = snapshot(contract, session, before) else {
                report.finding = Some(Finding::MissingPolicyState);
                report.finding_sequence = Some(sequence);
                return Ok(report);
            };
            let decision = evaluate(contract, &input, request, at);
            let disposition = if baseline || identical_contract {
                event.disposition
            } else {
                let (conflict, previous) = match mode {
                    Mode::Independent => (
                        recorded_conflict,
                        recorded_duplicate.then_some(Disposition::ApprovalUnavailable),
                    ),
                    Mode::Sequential => (
                        alternative_ids
                            .get(&request.id)
                            .is_some_and(|prior| *prior != commitment),
                        alternative_records.get(&commitment).copied(),
                    ),
                    Mode::Baseline => {
                        unreachable!("baseline uses the verified original disposition")
                    }
                };
                match (conflict, decision.verdict(), previous) {
                    (true, _, _) => Disposition::ConflictingIdentity,
                    (false, Verdict::Deny, _) => Disposition::Denied,
                    (false, Verdict::ApprovalRequired, None | Some(Disposition::Pending)) => {
                        Disposition::Pending
                    }
                    (false, Verdict::ApprovalRequired, Some(_)) => Disposition::ApprovalUnavailable,
                    (false, Verdict::Allow, Some(_)) => Disposition::Duplicate,
                    (false, Verdict::Allow, None) => Disposition::Reserved,
                }
            };
            let mut after = before;
            if disposition == Disposition::Reserved {
                after = reserved(after, request).ok_or(writwell_evidence::Error::Limit)?;
            }
            if mode == Mode::Sequential {
                alternative = after;
                if disposition != Disposition::ConflictingIdentity {
                    alternative_ids
                        .entry(request.id.clone())
                        .or_insert(commitment);
                    alternative_records.entry(commitment).or_insert(disposition);
                }
            }
            let material = decision.verdict() != event.verdict
                || decision.reason() != event.reason
                || disposition != event.disposition
                || after.consumed != event.after.consumed
                || after.confidentiality != event.after.confidentiality;
            let context = if baseline {
                "observed"
            } else if mode == Mode::Independent {
                "observed_context_comparison"
            } else if report.first_divergence.is_some() {
                "hypothetical_continuation"
            } else {
                "recorded_prefix"
            };
            if material && report.first_divergence.is_none() {
                report.first_divergence = Some(sequence);
            }
            original = event.after;
            original_ids.push(event.reservation.clone());
            report.comparisons.push(Comparison {
                sequence,
                request: request.id.clone(),
                commitment: event.request.commitment,
                original: view(event.verdict, event.reason, event.disposition, event.after),
                recomputed: Some(view(
                    decision.verdict(),
                    decision.reason(),
                    disposition,
                    after,
                )),
                recorded_execution: None,
                alternative_execution: (!baseline).then_some("hypothetical_or_unknown"),
                context,
                material_difference: material,
            });
        } else {
            let valid = match &receipt.event {
                Event::Session { change, state } => {
                    let next = session_change(original, *change, at);
                    if mode == Mode::Sequential {
                        advance(&mut alternative, at).ok_or(writwell_evidence::Error::Limit)?;
                        if *change == SessionChange::Terminated
                            && let Some(terminated) = session_change(alternative, *change, at)
                        {
                            alternative = terminated;
                        }
                    }
                    original = *state;
                    next == Some(*state) && trace.presigned_approval_event.is_none()
                }
                Event::ManagementV1 { change, .. } => {
                    administrative_expiry = change.invalidates_approvals();
                    trace.presigned_approval_event.is_none()
                }
                Event::ContextV1 { .. } => false,
                Event::ManagementDeniedV1 { .. } => {
                    report.management.as_mut().is_some_and(|context| {
                        context.fixed_administrative_denials.push(sequence);
                        trace.presigned_approval_event.is_none()
                    })
                }
                Event::WorkflowV1 {
                    identity,
                    status,
                    revision,
                    ..
                } => {
                    let workflow = report.workflow.get_or_insert(WorkflowReplay {
                        identity: *identity,
                        final_status: *status,
                        revision: *revision,
                        fixed_lifecycle_denials: Vec::new(),
                    });
                    workflow.final_status = *status;
                    workflow.revision = *revision;
                    trace.presigned_approval_event.is_none()
                }
                Event::WorkflowDeniedV1 { .. } => {
                    report.workflow.as_mut().is_some_and(|workflow| {
                        workflow.fixed_lifecycle_denials.push(sequence);
                        trace.presigned_approval_event.is_none()
                    })
                }
                Event::Approval {
                    request,
                    commitment,
                    change,
                    expires_at,
                } => {
                    trace
                        .approval(request, *commitment, *expires_at, *change, at)
                        .is_some()
                        && (*change != ApprovalChange::Expired
                            || administrative_expiry
                            || at >= *expires_at
                            || at >= original.expires_at
                            || original.terminated_at.is_some()
                            || report
                                .workflow
                                .as_ref()
                                .is_some_and(|workflow| !workflow.final_status.permits_dispatch()))
                }
                Event::Execution {
                    request,
                    commitment,
                    revision,
                    state,
                } => {
                    trace.presigned_approval_event.is_none()
                        && trace
                            .execution(
                                request,
                                *commitment,
                                *revision,
                                *state,
                                PolicyState {
                                    as_of: at,
                                    ..original
                                },
                            )
                            .is_some()
                }
                _ => false,
            };
            if !valid {
                report.finding = Some(Finding::InconsistentTransition);
                report.finding_sequence = Some(sequence);
                return Ok(report);
            }
        }
    }
    if trace.presigned_approval_event.is_some() {
        report.finding = Some(Finding::InconsistentTransition);
        return Ok(report);
    }
    for (comparison, id) in report.comparisons.iter_mut().zip(original_ids) {
        comparison.recorded_execution = id
            .as_ref()
            .and_then(|id| trace.reservations.get(id))
            .and_then(|entry| entry.outcome);
    }
    if mode == Mode::Baseline && report.first_divergence.is_some() {
        report.status = Status::Mismatch;
        report.finding = Some(Finding::DecisionMismatch);
        report.finding_sequence = report.first_divergence;
    } else {
        report.status = if mode == Mode::Baseline {
            Status::Matched
        } else {
            Status::Compared
        };
    }
    Ok(report)
}

fn view(
    verdict: Verdict,
    reason: ReasonCode,
    disposition: Disposition,
    state: PolicyState,
) -> DecisionView {
    DecisionView {
        verdict,
        reason,
        disposition,
        consumed: state.consumed,
        budget: state.budget,
        confidentiality: state.confidentiality,
    }
}

fn same_state(mut previous: PolicyState, current: PolicyState) -> bool {
    if previous.as_of > current.as_of {
        return false;
    }
    previous.as_of = current.as_of;
    previous == current
}

pub(crate) fn create_state(
    contract: &CompiledContract,
    id: &SessionId,
    at: Timestamp,
) -> Option<PolicyState> {
    let initial = SessionSnapshot::initial(contract, id.clone(), at).ok()?;
    Some(PolicyState {
        created_at: at,
        expires_at: initial.expires_at(),
        as_of: at,
        revision: 0,
        consumed: 0,
        budget: contract.policy().session().budget().max_dispatches(),
        confidentiality: writwell_core::Classification::Public,
        terminated_at: None,
    })
}

pub(crate) fn snapshot(
    contract: &CompiledContract,
    session: &SessionId,
    state: PolicyState,
) -> Option<SessionSnapshot> {
    let initial = SessionSnapshot::restore(
        contract,
        session.clone(),
        state.created_at,
        SessionCheckpoint {
            time: state.as_of,
            revision: state.revision,
            consumed: state.consumed.min(state.budget),
            confidentiality: state.confidentiality,
            terminated_at: state.terminated_at,
        },
    )?;
    (initial.expires_at() == state.expires_at
        && state.budget == contract.policy().session().budget().max_dispatches())
    .then_some(initial)
}

fn project(
    contract: &CompiledContract,
    id: &SessionId,
    mut state: PolicyState,
) -> Option<PolicyState> {
    let alternative = create_state(contract, id, state.created_at)?;
    state.expires_at = alternative.expires_at;
    state.budget = alternative.budget;
    state.terminated_at = state.terminated_at.filter(|at| *at < state.expires_at);
    Some(state)
}

pub(crate) fn reserved(mut state: PolicyState, request: &Request) -> Option<PolicyState> {
    let counters = reservation_counters(
        state.revision,
        state.consumed,
        state.confidentiality,
        request,
    )?;
    state.revision = counters.revision;
    state.consumed = counters.consumed;
    state.confidentiality = counters.confidentiality;
    Some(state)
}

pub(crate) fn advance(state: &mut PolicyState, at: Timestamp) -> Option<()> {
    if at < state.as_of {
        return None;
    }
    if state.as_of < state.expires_at && at >= state.expires_at && state.terminated_at.is_none() {
        state.revision = state.revision.checked_add(1)?;
    }
    state.as_of = at;
    Some(())
}

fn session_change(
    mut state: PolicyState,
    change: SessionChange,
    at: Timestamp,
) -> Option<PolicyState> {
    match change {
        SessionChange::Expired => {
            if state.as_of >= state.expires_at
                || at < state.expires_at
                || state.terminated_at.is_some()
            {
                return None;
            }
            advance(&mut state, at)?;
        }
        SessionChange::Terminated => {
            if state.terminated_at.is_some() || at >= state.expires_at {
                return None;
            }
            state.as_of = at;
            state.terminated_at = Some(at);
            state.revision = state.revision.checked_add(1)?;
        }
        SessionChange::OperatorEnrolled | SessionChange::OperatorCredentialRotated => {
            advance(&mut state, at)?;
        }
    }
    Some(state)
}
