//! Offline replay of ordered multi-context decisions.
use crate::replay::{Finding, Mode, Report, Status};
use serde::Serialize;
use std::collections::BTreeMap;
use writwell_contract::{
    CompiledContract, ReasonCode, SessionCheckpoint, SessionSnapshot, Verdict, evaluate,
};
use writwell_core::{DataFlow, RequestId, SessionId, Timestamp, WorkflowId};
use writwell_evidence::{
    Bundle, Chain, Error, Event, Execution, TrustedKey,
    contexts::{Change, Decision, Ingress, State, Transition},
    management::{Digest, Registry, RemoteTransport},
};

#[derive(Serialize)]
pub struct Analysis {
    pub final_owner_usage: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hypothetical_final_owner_usage: Option<u32>,
    pub evaluated_policies: Vec<Digest>,
    pub evaluations: Vec<Evaluation>,
}

#[derive(Serialize)]
pub struct Evaluation {
    pub sequence: u64,
    pub session: SessionId,
    pub workflow: Option<WorkflowId>,
    pub snapshot: Digest,
    pub ingress: Ingress,
    pub upstream: Option<RemoteTransport>,
    pub generation: u64,
    pub evaluated_policy: Digest,
    pub observed: Decision,
    pub hypothetical: Decision,
    pub recorded_verdict: Verdict,
    pub recomputed_verdict: Verdict,
    pub recorded_reason: ReasonCode,
    pub recomputed_reason: ReasonCode,
    pub prior_owner_usage: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prior_hypothetical_owner_usage: Option<u32>,
    pub recorded_execution: Option<Execution>,
    pub material_difference: bool,
}

pub(crate) fn analyze(
    mut report: Report,
    bundle: &Bundle,
    key: &TrustedKey,
    policy: &CompiledContract,
    other_policies: &[CompiledContract],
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
    let alternate_digest: Digest = policy.digest().to_string().parse()?;
    let mut policies = BTreeMap::from([(alternate_digest, policy)]);
    for other in other_policies {
        let digest = other.digest().to_string().parse()?;
        if policies.insert(digest, other).is_some() {
            return Err(Error::Context);
        }
    }
    let evaluated_policies: Vec<_> = policies.keys().copied().collect();
    let mut alternate = None;
    report.assumptions = if report.mode == Mode::Sequential {
        "Sequential comparison carries hypothetical reservation accounting and confidentiality forward in signed order. Observed management context stays fixed. Incompatible approval grants and hypothetical tool outcomes are excluded."
    } else {
        "Signed management transitions and actual accounting order are replayed. Counterfactual decisions use recorded pre-state without transferring incompatible grants or inventing execution."
    };
    for receipt in &bundle.receipts {
        if let Event::ContextV1 { change } = &receipt.event
            && let Transition::Evaluation {
                binding,
                ingress,
                request,
                verdict,
                reason,
                decision,
                classification,
                transfer,
                expires_at,
                ..
            } = change.as_ref()
        {
            let now = receipt.body.at;
            let recorded = authority.contexts().ok_or(Error::Context)?;
            let state = alternate.as_ref().unwrap_or(recorded);
            let registry = authority.management().ok_or(Error::Context)?;
            let session = state.sessions.get(&binding.session).ok_or(Error::Context)?;
            let selected = if report.mode == Mode::Baseline {
                session.policy
            } else {
                alternate_digest
            };
            let matching_policy = selected == session.policy;
            let missing_policy = !policies.contains_key(&selected);
            let policy = policies.get(&selected).copied().unwrap_or(policy);
            let stop = if missing_policy {
                Some(Finding::OriginalContractMismatch)
            } else if request.metadata.is_none() {
                Some(Finding::MissingAuthorizationMetadata)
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
                    final_owner_usage: recorded.used,
                    hypothetical_final_owner_usage: alternate.as_ref().map(|state| state.used),
                    evaluated_policies,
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
                    consumed: session
                        .used
                        .min(policy.policy().session().budget().max_dispatches()),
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
                    final_owner_usage: recorded.used,
                    hypothetical_final_owner_usage: alternate.as_ref().map(|state| state.used),
                    evaluated_policies,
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
            let applicable_grant = matching_policy
                .then(|| state.grant(binding, request.commitment, now))
                .flatten();
            let hypothetical = if !state.active(binding, &request.server, registry, now) {
                Decision::Inactive
            } else if recalculated.verdict() == Verdict::Deny {
                Decision::Denied
            } else if *transfer && state.confidentiality > *classification {
                Decision::Restricted
            } else if state.exhausted(binding) {
                Decision::Exhausted
            } else if recalculated.verdict() == Verdict::ApprovalRequired
                && applicable_grant.is_some()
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
            let prior_hypothetical_owner_usage = alternate.as_ref().map(|state| state.used);
            let grant = applicable_grant
                .filter(|_| {
                    hypothetical == Decision::Reserved
                        && recalculated.verdict() == Verdict::ApprovalRequired
                })
                .map(|(id, row)| (id.clone(), row.expires_at));
            let accepted = if let Some(state) = &mut alternate {
                let expiry = grant
                    .as_ref()
                    .map_or(*expires_at, |(_, end)| (*end).min(*expires_at));
                state
                    .apply(
                        &Transition::Evaluation {
                            binding: binding.clone(),
                            ingress: *ingress,
                            request: request.clone(),
                            verdict: recalculated.verdict(),
                            reason: recalculated.reason(),
                            decision: hypothetical,
                            classification: *classification,
                            transfer: *transfer,
                            expires_at: expiry,
                            approved: grant.map(|(id, _)| id),
                        },
                        registry,
                        now,
                    )
                    .is_ok()
            } else {
                true
            };
            if !accepted {
                report.finding = Some(Finding::UnsupportedSemantics);
                report.finding_sequence = Some(receipt.body.sequence);
                report.contexts = Some(Analysis {
                    final_owner_usage: recorded.used,
                    hypothetical_final_owner_usage: alternate.as_ref().map(|state| state.used),
                    evaluated_policies,
                    evaluations,
                });
                return Ok(report);
            }
            evaluations.push(Evaluation {
                sequence: receipt.body.sequence,
                session: binding.session.clone(),
                workflow: binding.workflow.clone(),
                snapshot: binding.snapshot,
                ingress: *ingress,
                upstream: registry
                    .server_revisions
                    .get(&binding.server_revision)
                    .ok_or(Error::Context)?
                    .record
                    .remote
                    .clone(),
                generation: binding.generation,
                evaluated_policy: selected,
                observed: *decision,
                hypothetical,
                recorded_verdict: *verdict,
                recomputed_verdict: recalculated.verdict(),
                recorded_reason: *reason,
                recomputed_reason: recalculated.reason(),
                prior_owner_usage: recorded.used,
                prior_hypothetical_owner_usage,
                recorded_execution: outcomes.get(&request.id).copied(),
                material_difference: differs,
            });
        }
        if report.mode == Mode::Sequential
            && let Event::ContextV1 { change } = &receipt.event
        {
            match change.as_ref() {
                Transition::Initialize { budget } => alternate = Some(State::new(*budget)?),
                admin @ Transition::Administration { .. } => {
                    let simulated = alternate.as_mut().ok_or(Error::Context)?;
                    let recorded = authority.contexts().ok_or(Error::Context)?;
                    let registry = authority.management().ok_or(Error::Context)?;
                    if apply_admin(
                        simulated,
                        recorded,
                        registry,
                        admin,
                        alternate_digest,
                        receipt.body.at,
                    )
                    .is_err()
                    {
                        report.finding = Some(Finding::UnsupportedSemantics);
                        report.finding_sequence = Some(receipt.body.sequence);
                        report.contexts = Some(Analysis {
                            final_owner_usage: recorded.used,
                            hypothetical_final_owner_usage: Some(simulated.used),
                            evaluated_policies,
                            evaluations,
                        });
                        return Ok(report);
                    }
                }
                Transition::Evaluation { .. } | Transition::Execution { .. } => {}
            }
        }
        authority.accept(receipt)?;
    }
    report.contexts = Some(Analysis {
        final_owner_usage: authority.contexts().map_or(0, |state| state.used),
        hypothetical_final_owner_usage: alternate.as_ref().map(|state| state.used),
        evaluated_policies,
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

fn apply_admin(
    simulated: &mut State,
    recorded: &State,
    registry: &Registry,
    transition: &Transition,
    policy: Digest,
    at: Timestamp,
) -> Result<(), Error> {
    if let Transition::Administration {
        expected,
        change: Change::Review { id, .. },
        ..
    } = transition
    {
        let session = &recorded
            .requests
            .get(id)
            .ok_or(Error::Context)?
            .binding
            .session;
        let original = recorded.sessions.get(session).ok_or(Error::Context)?;
        // Keep the ordering of recorded administrative decisions. An original
        // review conveys no new authority under an alternative contract.
        if original.policy != policy {
            if simulated.revision != *expected {
                return Err(Error::Continuity);
            }
            simulated.revision = expected.checked_add(1).ok_or(Error::Limit)?;
            return Ok(());
        }
    }
    simulated.apply(transition, registry, at)
}
