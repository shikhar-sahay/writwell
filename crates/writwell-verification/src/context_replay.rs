//! Offline replay of ordered multi-context decisions.
use crate::replay::{Finding, Mode, Report, Status};
use serde::Serialize;
use std::collections::BTreeMap;
use writwell_contract::{
    CompiledContract, ReasonCode, SessionCheckpoint, SessionSnapshot, Verdict, evaluate,
};
use writwell_core::{DataFlow, RequestId, SessionId, WorkflowId};
use writwell_evidence::{
    Bundle, Chain, Error, Event, Execution, TrustedKey,
    contexts::{Decision, Transition},
    management::Digest,
};

#[derive(Serialize)]
pub struct Analysis {
    pub final_owner_usage: u32,
    pub evaluations: Vec<Evaluation>,
}

#[derive(Serialize)]
pub struct Evaluation {
    pub sequence: u64,
    pub session: SessionId,
    pub workflow: Option<WorkflowId>,
    pub snapshot: Digest,
    pub observed: Decision,
    pub hypothetical: Decision,
    pub recorded_verdict: Verdict,
    pub recomputed_verdict: Verdict,
    pub recorded_reason: ReasonCode,
    pub recomputed_reason: ReasonCode,
    pub prior_owner_usage: u32,
    pub recorded_execution: Option<Execution>,
    pub material_difference: bool,
}

pub(crate) fn analyze(
    mut report: Report,
    bundle: &Bundle,
    key: &TrustedKey,
    policy: &CompiledContract,
) -> Result<Report, Error> {
    let mut authority = Chain::new(
        bundle.manifest.chain,
        bundle.manifest.context.clone(),
        key.clone(),
    )?;
    let outcomes: BTreeMap<&RequestId, Execution> = bundle
        .receipts
        .iter()
        .filter_map(|receipt| match &receipt.event {
            Event::ContextV1 { change } => match change.as_ref() {
                Transition::Execution { id, outcome } => Some((id, *outcome)),
                _ => None,
            },
            _ => None,
        })
        .collect();
    let mut evaluations = Vec::new();
    report.assumptions = "Signed management transitions and actual accounting order are replayed. Counterfactual decisions use recorded pre-state without transferring incompatible grants or inventing execution.";
    for receipt in &bundle.receipts {
        if let Event::ContextV1 { change } = &receipt.event
            && let Transition::Evaluation {
                binding,
                request,
                verdict,
                reason,
                decision,
                classification,
                transfer,
                approved,
                ..
            } = change.as_ref()
        {
            let now = receipt.body.at;
            let state = authority.contexts().ok_or(Error::Context)?;
            let registry = authority.management().ok_or(Error::Context)?;
            let session = state.sessions.get(&binding.session).ok_or(Error::Context)?;
            let stop = if report.mode == Mode::Baseline
                && policy.digest().to_string() != session.policy.to_string()
            {
                Some(Finding::OriginalContractMismatch)
            } else if request.metadata.is_none() {
                Some(Finding::MissingAuthorizationMetadata)
            } else if report.mode == Mode::Sequential && report.first_divergence.is_some() {
                Some(Finding::UnsupportedSemantics)
            } else {
                let snapshot = registry
                    .snapshots
                    .get(&binding.snapshot)
                    .ok_or(Error::Context)?;
                let policy_matches = policy.policy().selectors().all(|selector| {
                    snapshot
                        .servers
                        .get(&selector.server)
                        .and_then(|key| registry.server_revisions.get(key))
                        .is_some_and(|record| {
                            record.record.pins.iter().any(|pin| {
                                pin.tool == selector.tool && pin.action == selector.action
                            })
                        })
                }) && snapshot.servers.values().all(|key| {
                    registry.server_revisions.get(key).is_some_and(|row| {
                        row.record.pins.iter().all(|pin| match &pin.flow {
                            DataFlow::Transfer { destination, .. } => {
                                policy.policy().declares_destination(destination)
                            }
                            _ => true,
                        })
                    })
                });
                (!policy_matches).then_some(Finding::IncompatibleSnapshot)
            };
            if let Some(finding) = stop {
                report.finding = Some(finding);
                report.finding_sequence = Some(receipt.body.sequence);
                report.contexts = Some(Analysis {
                    final_owner_usage: state.used,
                    evaluations,
                });
                return Ok(report);
            }
            let Some(checkpoint) = SessionSnapshot::restore(
                policy,
                binding.session.clone(),
                session.created_at,
                SessionCheckpoint {
                    time: now,
                    revision: session.revision.max(u64::from(session.used)),
                    consumed: session.used,
                    confidentiality: if *transfer {
                        session.confidentiality.max(state.confidentiality)
                    } else {
                        session.confidentiality
                    },
                    terminated_at: None,
                },
            ) else {
                report.finding = Some(Finding::MissingPolicyState);
                report.finding_sequence = Some(receipt.body.sequence);
                report.contexts = Some(Analysis {
                    final_owner_usage: state.used,
                    evaluations,
                });
                return Ok(report);
            };
            let recalculated = evaluate(
                policy,
                &checkpoint,
                request.metadata.as_ref().ok_or(Error::Context)?,
                now,
            );
            let hypothetical = if !state.active(binding, &request.server, registry, now) {
                Decision::Inactive
            } else if recalculated.verdict() == Verdict::Deny {
                Decision::Denied
            } else if *transfer && state.confidentiality > *classification {
                Decision::Restricted
            } else if state.exhausted(binding) {
                Decision::Exhausted
            } else if recalculated.verdict() == Verdict::ApprovalRequired
                && approved.is_some()
                && policy.digest().to_string() == session.policy.to_string()
            {
                Decision::Reserved
            } else if state.matching(binding, request.commitment).is_some() {
                Decision::Duplicate
            } else if recalculated.verdict() == Verdict::ApprovalRequired {
                Decision::Pending
            } else {
                Decision::Reserved
            };
            let differs = hypothetical != *decision
                || recalculated.verdict() != *verdict
                || recalculated.reason() != *reason;
            if differs && report.first_divergence.is_none() {
                report.first_divergence = Some(receipt.body.sequence);
            }
            evaluations.push(Evaluation {
                sequence: receipt.body.sequence,
                session: binding.session.clone(),
                workflow: binding.workflow.clone(),
                snapshot: binding.snapshot,
                observed: *decision,
                hypothetical,
                recorded_verdict: *verdict,
                recomputed_verdict: recalculated.verdict(),
                recorded_reason: *reason,
                recomputed_reason: recalculated.reason(),
                prior_owner_usage: state.used,
                recorded_execution: outcomes.get(&request.id).copied(),
                material_difference: differs,
            });
        }
        authority.accept(receipt)?;
    }
    report.contexts = Some(Analysis {
        final_owner_usage: authority.contexts().map_or(0, |state| state.used),
        evaluations,
    });
    report.status = match (report.mode, report.first_divergence) {
        (Mode::Baseline, None) => Status::Matched,
        (Mode::Baseline, Some(sequence)) => {
            report.finding = Some(Finding::DecisionMismatch);
            report.finding_sequence = Some(sequence);
            Status::Mismatch
        }
        _ => Status::Compared,
    };
    Ok(report)
}
