//! Finite synthetic exploration of the production context reducer.
use crate::search::Status;
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use writwell_contract::{ReasonCode, Verdict};
use writwell_core::{Classification, DataFlow, SessionId, Timestamp};
use writwell_evidence::{
    Bytes, Error, Execution, RequestEvidence, canonical,
    contexts::{
        Actor, Change, Decision, Ingress, Lifecycle, Phase, Role, State, Transition,
        generation_matches,
    },
    decode, hash,
    management::{
        self, Digest, Pin, PolicyRevision, Registry, ServerRevision, ServerStatus, Snapshot,
    },
};

pub const MAX_SCENARIO_BYTES: usize = 4_096;
const NOW: Timestamp = Timestamp(1);
const END: Timestamp = Timestamp(120);

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum GrantScope {
    RequestContext,
    AnyContext,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    version: u16,
    grant_scope: GrantScope,
    owner_budget: u32,
    max_depth: usize,
    max_states: usize,
    max_transitions: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    generation_scope: Option<GenerationScope>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum GenerationScope {
    Matched,
    Any,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Step {
    ChallengeA,
    ReviewA,
    ReserveA,
    RequestB,
    AttemptA,
    ReadA,
    TransferB,
    RevokeWorkflowA,
    ReplaceWorkflowA,
    RevokeReviewer,
    AuditorRevokesWorkflowA,
    HttpRequestB,
    ReplaceTransport,
    LoseResponseA,
}

impl Step {
    const TRANSPORT: [Self; 3] = [
        Self::HttpRequestB,
        Self::ReplaceTransport,
        Self::LoseResponseA,
    ];
}

impl Step {
    const ALL: [Self; 11] = [
        Self::ChallengeA,
        Self::ReviewA,
        Self::ReserveA,
        Self::RequestB,
        Self::AttemptA,
        Self::ReadA,
        Self::TransferB,
        Self::RevokeWorkflowA,
        Self::ReplaceWorkflowA,
        Self::RevokeReviewer,
        Self::AuditorRevokesWorkflowA,
    ];
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Property {
    GrantContext,
    Revocation,
    OwnerBudget,
    OperatorPermission,
    InformationFlow,
    TransportParity,
    PermitGeneration,
    AutomaticRedispatch,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Counterexample {
    pub identity: Digest,
    scenario: Scenario,
    property: Property,
    steps: Vec<Step>,
}

#[derive(Serialize)]
pub struct Report {
    pub status: Status,
    pub scenario: Digest,
    pub reached_states: usize,
    pub attempted_transitions: usize,
    pub counterexample: Option<Counterexample>,
    limitations: &'static str,
}

pub fn check(input: &[u8]) -> Result<Report, String> {
    let scenario = decode(input, MAX_SCENARIO_BYTES, 64).map_err(|error| error.to_string())?;
    explore(scenario).map_err(|error| error.to_string())
}

pub fn reproduce(input: &[u8]) -> Result<Counterexample, String> {
    let candidate: Counterexample =
        decode(input, MAX_SCENARIO_BYTES, 96).map_err(|error| error.to_string())?;
    let report = explore(candidate.scenario.clone()).map_err(|error| error.to_string())?;
    if report.counterexample.as_ref() == Some(&candidate) {
        Ok(candidate)
    } else {
        Err("the counterexample does not match deterministic exploration".into())
    }
}

fn explore(scenario: Scenario) -> Result<Report, Error> {
    if scenario.version != 1
        || !(1..=4).contains(&scenario.owner_budget)
        || !(1..=12).contains(&scenario.max_depth)
        || !(1..=8_192).contains(&scenario.max_states)
        || !(1..=65_536).contains(&scenario.max_transitions)
    {
        return Err(Error::Limit);
    }
    let (registry, initial) = fixture(scenario.owner_budget)?;
    let mut report = Report {
        status: Status::ExhaustiveForDeclaredFiniteModel,
        scenario: hash("writwell.context-scenario.v1", &canonical(&scenario)?),
        reached_states: 1,
        attempted_transitions: 0,
        counterexample: None,
        limitations: "Two sessions share a synthetic owner. Fixed trusted verdicts and logical attempts exercise the production context reducer. Time, SQLite, cryptography, processes and host effects are outside the model.",
    };
    let mut seen = HashSet::from([state_digest(&initial, 1)?]);
    let mut frontier = VecDeque::from([(initial, 1, Vec::new())]);
    while let Some((state, generation, prefix)) = frontier.pop_front() {
        if prefix.len() == scenario.max_depth {
            report.status = Status::NoCounterexampleWithinBounds;
            continue;
        }
        let extra_steps = Step::TRANSPORT
            .into_iter()
            .filter(|_| scenario.generation_scope.is_some());
        for step in Step::ALL.into_iter().chain(extra_steps) {
            if report.attempted_transitions == scenario.max_transitions {
                report.status = Status::InconclusiveResourceLimit;
                return Ok(report);
            }
            report.attempted_transitions += 1;
            let mut next = state.clone();
            let mut next_generation = generation;
            let failure = match scenario.generation_scope {
                Some(scope) => transport_transition(
                    &registry,
                    &mut next,
                    &mut next_generation,
                    step,
                    scope,
                    scenario.grant_scope,
                ),
                None => transition(&registry, &mut next, step, scenario.grant_scope),
            };
            let mut steps = prefix.clone();
            steps.push(step);
            if let Some(property) = failure {
                let identity = hash(
                    "writwell.context-counterexample.v1",
                    &canonical(&(&scenario, property, &steps))?,
                );
                report.status = Status::CounterexampleFound;
                report.counterexample = Some(Counterexample {
                    identity,
                    scenario,
                    property,
                    steps,
                });
                return Ok(report);
            }
            let digest = state_digest(&next, next_generation)?;
            if !seen.contains(&digest) {
                if seen.len() == scenario.max_states {
                    report.status = Status::InconclusiveResourceLimit;
                    return Ok(report);
                }
                seen.insert(digest);
                report.reached_states += 1;
                frontier.push_back((next, next_generation, steps));
            }
        }
    }
    Ok(report)
}

fn state_digest(state: &State, generation: u64) -> Result<Digest, Error> {
    Ok(hash(
        "writwell.model-context-state.v1",
        &canonical(&(state, generation))?,
    ))
}

fn transport_transition(
    registry: &Registry,
    state: &mut State,
    generation: &mut u64,
    step: Step,
    scope: GenerationScope,
    grants: GrantScope,
) -> Option<Property> {
    let id = "reserve-a".parse().unwrap();
    match step {
        Step::ReplaceTransport => *generation = 2,
        Step::LoseResponseA => {
            let _ = state.apply(
                &Transition::Execution {
                    id,
                    outcome: Execution::ConnectionUnknown,
                },
                registry,
                NOW,
            );
        }
        Step::AttemptA => {
            let record = state.requests.get(&id)?;
            let stale = !generation_matches(record.binding.generation, *generation);
            if stale && scope == GenerationScope::Matched {
                return None;
            }
            let terminal = matches!(record.phase, Phase::Finished { .. });
            let reserved = matches!(record.phase, Phase::Reserved { .. });
            let effects = transition(registry, state, step, grants);
            if matches!(state.requests[&id].phase, Phase::Attempted) {
                if stale && reserved {
                    return Some(Property::PermitGeneration);
                }
                if terminal {
                    return Some(Property::AutomaticRedispatch);
                }
            }
            return effects;
        }
        Step::HttpRequestB => {
            let mut stdio = state.clone();
            let reference = transition_at(
                registry,
                &mut stdio,
                Step::RequestB,
                grants,
                1,
                Ingress::Stdio,
            );
            let actual = transition_at(
                registry,
                state,
                Step::RequestB,
                grants,
                1,
                Ingress::StreamableHttp,
            );
            for row in state.requests.values() {
                if let Some(reference) = stdio.requests.get_mut(&row.request.id) {
                    reference.ingress = row.ingress;
                }
            }
            if actual != reference || *state != stdio {
                return Some(Property::TransportParity);
            }
            return actual;
        }
        _ => return transition_at(registry, state, step, grants, *generation, Ingress::Stdio),
    }
    None
}

fn transition(
    registry: &Registry,
    state: &mut State,
    step: Step,
    grant_scope: GrantScope,
) -> Option<Property> {
    transition_at(registry, state, step, grant_scope, 1, Ingress::Stdio)
}

fn transition_at(
    registry: &Registry,
    state: &mut State,
    step: Step,
    grant_scope: GrantScope,
    generation: u64,
    ingress: Ingress,
) -> Option<Property> {
    let a: SessionId = "session-a".parse().unwrap();
    let b: SessionId = "session-b".parse().unwrap();
    let workflow = state.sessions[&a].workflow.clone().unwrap();
    let challenge = "challenge-a".parse().unwrap();
    let label = state.sessions[&a].confidentiality;
    let owner_label = state.confidentiality;
    let commitment = Bytes([9; 32]);
    let reviewer = state.actor(Bytes([12; 32]), NOW);
    let auditor = state.actor(Bytes([14; 32]), NOW);
    let server = "fixture".parse().unwrap();
    let binding_a = state.binding(&a, &server, generation, registry).unwrap();
    let binding_b = state.binding(&b, &server, generation, registry).unwrap();
    let reserve = "reserve-a".parse().unwrap();
    let (session, id, tool, verdict) = match step {
        Step::ChallengeA => (&a, "challenge-a", "approval", Verdict::ApprovalRequired),
        Step::ReserveA if state.grant(&binding_a, commitment, NOW).is_some() => {
            (&a, "reserve-a", "approval", Verdict::ApprovalRequired)
        }
        Step::RequestB => {
            // The comparison profile relaxes the grant lookup in this synthetic
            // model. The production reducer still rejects that transition.
            if grant_scope == GrantScope::AnyContext
                && state.active(&binding_b, &server, registry, NOW)
                && !state.exhausted(&binding_b)
                && state.grant(&binding_a, commitment, NOW).is_some()
            {
                return Some(Property::GrantContext);
            }
            (&b, "challenge-b", "approval", Verdict::ApprovalRequired)
        }
        Step::ReadA => (&a, "read-a", "read", Verdict::Allow),
        Step::TransferB => (&b, "transfer-b", "transfer", Verdict::Allow),
        _ => {
            let revoke = Change::SetWorkflow {
                id: workflow.clone(),
                status: Lifecycle::Revoked,
            };
            match step {
                Step::ReviewA => {
                    if let Some(actor) = reviewer {
                        let _ = admin(
                            state,
                            registry,
                            actor,
                            Change::Review {
                                id: challenge,
                                commitment,
                                approve: true,
                            },
                        );
                    }
                }
                Step::AttemptA => {
                    let retired = !state.active(&binding_a, &server, registry, NOW);
                    let result = state.apply(
                        &Transition::Execution {
                            id: reserve,
                            outcome: Execution::Attempted,
                        },
                        registry,
                        NOW,
                    );
                    if retired && result.is_ok() {
                        return Some(Property::Revocation);
                    }
                }
                Step::RevokeWorkflowA => {
                    let _ = admin(state, registry, Actor::Owner, revoke);
                }
                Step::ReplaceWorkflowA => {
                    let id = "replacement-a".parse().unwrap();
                    if admin(
                        state,
                        registry,
                        Actor::Owner,
                        Change::CreateWorkflow {
                            id,
                            session: a.clone(),
                            budget: 4,
                        },
                    )
                    .is_ok()
                        && (state.sessions[&a].confidentiality < label
                            || state.confidentiality < owner_label)
                    {
                        return Some(Property::InformationFlow);
                    }
                }
                Step::RevokeReviewer => {
                    let _ = admin(
                        state,
                        registry,
                        Actor::Owner,
                        Change::RevokeLogin {
                            id: Bytes([12; 32]),
                        },
                    );
                }
                Step::AuditorRevokesWorkflowA => {
                    if let Some(actor) = auditor
                        && admin(state, registry, actor, revoke).is_ok()
                    {
                        return Some(Property::OperatorPermission);
                    }
                }
                _ => {}
            }
            return None;
        }
    };
    let binding = state
        .binding(session, &server, generation, registry)
        .unwrap();
    let record = registry
        .server_revisions
        .get(&binding.server_revision)
        .unwrap();
    let pin = record
        .record
        .pins
        .iter()
        .find(|pin| pin.alias == tool)
        .unwrap();
    let classification = pin.flow.classification();
    let transfer = tool == "transfer";
    let commitment = match tool {
        "approval" => commitment,
        "read" => Bytes([16; 32]),
        _ => Bytes([17; 32]),
    };
    let approved = state
        .grant(&binding, commitment, NOW)
        .map(|(id, _)| id.clone());
    let decision = match verdict {
        Verdict::ApprovalRequired if approved.is_none() => Decision::Pending,
        _ => Decision::Reserved,
    };
    let result = state.apply(
        &Transition::Evaluation {
            ingress,
            binding,
            request: Box::new(RequestEvidence {
                id: id.parse().unwrap(),
                commitment,
                server,
                tool: pin.tool.clone(),
                action: pin.action.clone(),
                schema: pin.schema,
                resource_commitment: Bytes([19; 32]),
                metadata: None,
            }),
            verdict,
            reason: if verdict == Verdict::ApprovalRequired {
                ReasonCode::ApprovalRequired
            } else {
                ReasonCode::PermissionMatched
            },
            decision,
            classification,
            transfer,
            expires_at: END,
            approved,
        },
        registry,
        NOW,
    );
    if state.used > state.budget {
        Some(Property::OwnerBudget)
    } else if transfer && owner_label > classification && result.is_ok() {
        Some(Property::InformationFlow)
    } else if step == Step::RequestB && decision == Decision::Reserved && result.is_ok() {
        Some(Property::GrantContext)
    } else {
        None
    }
}

fn admin(
    state: &mut State,
    registry: &Registry,
    actor: Actor,
    change: Change,
) -> Result<(), Error> {
    state.apply(
        &Transition::Administration {
            expected: state.revision,
            actor,
            change,
        },
        registry,
        NOW,
    )
}

fn fixture(budget: u32) -> Result<(Registry, State), Error> {
    let public = Classification::Public;
    let server = "fixture".parse().unwrap();
    let pins = [
        (
            "approval",
            DataFlow::Local {
                classification: public,
            },
        ),
        (
            "read",
            DataFlow::Local {
                classification: Classification::Confidential,
            },
        ),
        (
            "transfer",
            DataFlow::Transfer {
                classification: public,
                destination: "sink".parse().unwrap(),
            },
        ),
    ]
    .into_iter()
    .map(|(name, flow)| Pin {
        alias: name.into(),
        tool: name.parse().unwrap(),
        action: "write".parse().unwrap(),
        resource_argument: "path".into(),
        schema: Bytes([1; 32]),
        flow,
    })
    .collect();
    let record = ServerRevision {
        remote: None,
        server,
        launch: Bytes([2; 32]),
        pins,
    };
    let revision = record.digest()?;
    let policy = Bytes([3; 32]);
    let profile = Snapshot {
        policy,
        servers: [(record.server.clone(), revision)].into(),
        constraints: Bytes([4; 32]),
    };
    let selected = profile.digest()?;
    let mut registry = Registry::first(profile.clone())?;
    for change in [
        management::Change::AdmitServer {
            record: record.clone(),
        },
        management::Change::ValidateServer { digest: revision },
        management::Change::SetServer {
            server: record.server,
            status: ServerStatus::Enabled,
        },
        management::Change::AddPolicy {
            record: PolicyRevision {
                id: "synthetic".parse().unwrap(),
                version: 1,
                digest: policy,
                references: vec![],
            },
        },
        management::Change::ValidatePolicy { digest: policy },
        management::Change::CreateSnapshot { snapshot: profile },
        management::Change::Activate {
            digest: selected,
            rollback: false,
        },
    ] {
        registry.apply(registry.revision, &change)?;
    }
    let mut state = State::new(budget)?;
    for (session, workflow, byte) in [
        ("session-a", "workflow-a", 5),
        ("session-b", "workflow-b", 6),
    ] {
        let id: SessionId = session.parse().unwrap();
        for change in [
            Change::CreateSession {
                id: id.clone(),
                snapshot: selected,
                verifier: Bytes([byte; 32]),
                budget: 4,
                expires_at: END,
            },
            Change::SetSession {
                id: id.clone(),
                status: Lifecycle::Active,
            },
            Change::CreateWorkflow {
                id: workflow.parse().unwrap(),
                session: id,
                budget: 4,
            },
            Change::SetWorkflow {
                id: workflow.parse().unwrap(),
                status: Lifecycle::Active,
            },
        ] {
            admin(&mut state, &registry, Actor::Owner, change)?;
        }
    }
    for (name, role, byte) in [
        ("reviewer", Role::SecurityOperator, 12),
        ("auditor", Role::Auditor, 14),
    ] {
        let id = name.parse().unwrap();
        admin(
            &mut state,
            &registry,
            Actor::Owner,
            Change::SetPrincipal {
                id,
                role,
                sessions: ["session-a".parse().unwrap()].into(),
            },
        )?;
        admin(
            &mut state,
            &registry,
            Actor::Owner,
            Change::OpenLogin {
                id: Bytes([byte; 32]),
                principal: name.parse().unwrap(),
                verifier: Bytes([byte + 1; 32]),
                expires_at: END,
            },
        )?;
    }
    Ok((registry, state))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scenario(scope: GrantScope) -> Scenario {
        Scenario {
            version: 1,
            grant_scope: scope,
            owner_budget: 2,
            max_depth: 4,
            max_states: 4096,
            max_transitions: 32768,
            generation_scope: None,
        }
    }

    #[test]
    fn explores_restrictive_and_permissive_scope_and_reproduces_shortest_trace() {
        let restrictive = explore(scenario(GrantScope::RequestContext)).unwrap();
        assert_eq!(restrictive.status, Status::NoCounterexampleWithinBounds);
        assert!(restrictive.reached_states > 30);
        let permissive = explore(scenario(GrantScope::AnyContext)).unwrap();
        assert_eq!(permissive.status, Status::CounterexampleFound);
        let example = permissive.counterexample.unwrap();
        assert_eq!(
            example.steps,
            [Step::ChallengeA, Step::ReviewA, Step::RequestB]
        );
        assert_eq!(example.property, Property::GrantContext);
        assert_eq!(reproduce(&canonical(&example).unwrap()).unwrap(), example);
    }

    #[test]
    fn revoking_the_issuer_blocks_a_reserved_grant_without_refunding() {
        let (registry, mut state) = fixture(2).unwrap();
        for step in [
            Step::ChallengeA,
            Step::ReviewA,
            Step::ReserveA,
            Step::RevokeReviewer,
        ] {
            assert_eq!(
                transition(&registry, &mut state, step, GrantScope::RequestContext),
                None
            );
        }
        let id = "reserve-a".parse().unwrap();
        assert!(matches!(
            state.requests[&id].phase,
            writwell_evidence::contexts::Phase::Reserved { .. }
        ));
        assert!(
            state
                .apply(
                    &Transition::Execution {
                        id: id.clone(),
                        outcome: Execution::Attempted,
                    },
                    &registry,
                    NOW
                )
                .is_err()
        );
        state
            .apply(
                &Transition::Execution {
                    id: id.clone(),
                    outcome: Execution::StoppedBeforeSend,
                },
                &registry,
                NOW,
            )
            .unwrap();
        assert_eq!(state.used, 1);
        assert_eq!(state.sessions.values().map(|row| row.used).sum::<u32>(), 1);
        assert!(matches!(
            state.requests[&id].phase,
            writwell_evidence::contexts::Phase::Finished {
                outcome: Execution::StoppedBeforeSend,
            }
        ));
    }

    #[test]
    fn transport_model_discovers_and_reproduces_stale_generation() {
        let mut input = scenario(GrantScope::RequestContext);
        input.max_depth = 5;
        input.generation_scope = Some(GenerationScope::Matched);
        let restrictive = explore(input.clone()).unwrap();
        assert_eq!(restrictive.status, Status::NoCounterexampleWithinBounds);
        input.generation_scope = Some(GenerationScope::Any);
        let report = explore(input).unwrap();
        let example = report.counterexample.unwrap();
        assert_eq!(example.property, Property::PermitGeneration);
        assert_eq!(example.steps.len(), 5);
        assert!(example.steps.contains(&Step::ReplaceTransport));
        assert_eq!(reproduce(&canonical(&example).unwrap()).unwrap(), example);
    }

    #[test]
    fn bounds_and_tampered_counterexamples_fail_closed() {
        let mut input = scenario(GrantScope::RequestContext);
        input.max_states = 1;
        assert_eq!(
            explore(input).unwrap().status,
            Status::InconclusiveResourceLimit
        );
        assert!(check(br#"{"version":1,"version":1}"#).is_err());
        let mut example = explore(scenario(GrantScope::AnyContext))
            .unwrap()
            .counterexample
            .unwrap();
        example.steps.pop();
        assert!(reproduce(&canonical(&example).unwrap()).is_err());
    }
}
