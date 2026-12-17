use crate::replay::{advance, create_state, reserved, snapshot};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use writwell_contract::{
    CompiledContract, ReasonCode, Verdict, WorkflowAction, WorkflowState, compile, evaluate,
};
use writwell_core::{
    Action, Classification, DataFlow, DestinationId, Request, RequestId, ResourceLabel, SessionId,
    Timestamp, ToolId,
};
use writwell_evidence::{Bytes, PolicyState, canonical, decode, hash};

pub const MODEL_VERSION: u16 = 1;
pub const WORKFLOW_MODEL_VERSION: u16 = 2;
pub const MAX_SCENARIO_BYTES: usize = 128 * 1024;
pub const MAX_COUNTEREXAMPLE_BYTES: usize = 256 * 1024;
const MAX_REQUESTS: usize = 16;
const MAX_TIMES: usize = 16;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Bounds {
    pub depth: u16,
    pub states: u32,
    pub transitions: u32,
}

impl Bounds {
    pub fn valid(self) -> bool {
        self.depth <= 32
            && (1..=50_000).contains(&self.states)
            && (1..=500_000).contains(&self.transitions)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Operation {
    pub request: Request,
    /// Finite symbol for an otherwise opaque validated argument commitment.
    pub payload: u8,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Invariant {
    AuthorizationSafety {},
    ExplicitDenyPrecedence {},
    BudgetSafety {},
    ApprovalNecessity {},
    SingleUseApproval {},
    ApprovalBinding {},
    ConfidentialityMonotonicity {},
    DestinationClearance {},
    SessionTermination {},
    WorkflowDispatchRequiresActive {},
    DuplicateProtection {},
    RecoverySafety {},
    NeverAuthorizeResource {
        resource: ResourceLabel,
    },
    AlwaysRequireApproval {
        tool: ToolId,
    },
    NeverTransfer {
        destination: DestinationId,
        from: Classification,
    },
    NeverDispatchTransfer {
        destination: DestinationId,
        from: Classification,
    },
    NeverAuthorizeActionAtOrAbove {
        action: Action,
        from: Classification,
    },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub version: u16,
    pub contract: String,
    pub session: SessionId,
    pub times: Vec<Timestamp>,
    pub approval_seconds: u16,
    pub requests: Vec<Operation>,
    pub invariants: Vec<Invariant>,
    pub bounds: Bounds,
}

pub struct Model {
    pub(crate) scenario: Scenario,
    pub(crate) contract: CompiledContract,
    pub(crate) identity: Bytes<32>,
    pub(crate) initial: State,
}

impl Model {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let scenario =
            decode(bytes, MAX_SCENARIO_BYTES, 8000).map_err(|error| error.to_string())?;
        Self::new(scenario)
    }

    pub fn new(scenario: Scenario) -> Result<Self, String> {
        if !matches!(scenario.version, MODEL_VERSION | WORKFLOW_MODEL_VERSION) {
            return Err("unsupported model version".into());
        }
        if scenario.times.is_empty()
            || scenario.times.len() > MAX_TIMES
            || !scenario.times.windows(2).all(|times| times[0] < times[1])
            || scenario
                .times
                .last()
                .is_some_and(|time| time.0 > i64::MAX as u64 - 86_400)
            || scenario.requests.is_empty()
            || scenario.requests.len() > MAX_REQUESTS
            || scenario.invariants.is_empty()
            || scenario.invariants.len() > 32
            || !(1..=300).contains(&scenario.approval_seconds)
            || !scenario.bounds.valid()
        {
            return Err("invalid finite scenario bounds, time, request list or invariants".into());
        }
        for (index, operation) in scenario.requests.iter().enumerate() {
            if scenario.requests[..index].contains(operation) {
                return Err("duplicate finite operation".into());
            }
        }
        if scenario.version == MODEL_VERSION
            && scenario
                .invariants
                .iter()
                .any(|rule| matches!(rule, Invariant::WorkflowDispatchRequiresActive {}))
        {
            return Err("workflow invariant requires scenario version 2".into());
        }
        let invariants = scenario
            .invariants
            .iter()
            .map(canonical)
            .collect::<Result<BTreeSet<_>, _>>()
            .map_err(|error| error.to_string())?;
        if invariants.len() != scenario.invariants.len() {
            return Err("duplicate invariant".into());
        }
        let contract = compile(scenario.contract.as_bytes()).map_err(|error| error.to_string())?;
        let policy = create_state(&contract, &scenario.session, scenario.times[0])
            .ok_or("invalid initial session time")?;
        let initial = State {
            policy,
            time_index: 0,
            ledger: vec![None; scenario.requests.len()],
            workflow: (scenario.version == WORKFLOW_MODEL_VERSION).then_some(WorkflowProjection {
                lifecycle: WorkflowState::Configured,
                revision: 0,
            }),
        };
        let identity = hash(
            "writwell.verification.scenario.v1",
            &canonical(&scenario).map_err(|error| error.to_string())?,
        );
        Ok(Self {
            scenario,
            contract,
            identity,
            initial,
        })
    }

    pub fn identity(&self) -> Bytes<32> {
        self.identity
    }
    pub fn contract_digest(&self) -> String {
        self.contract.digest().to_string()
    }
    pub fn bounds(&self) -> Bounds {
        self.scenario.bounds
    }

    pub(crate) fn actions(&self, state: &State) -> Vec<Transition> {
        let mut actions = Vec::new();
        for (index, entry) in state.ledger.iter().enumerate() {
            let slot = u8::try_from(index).expect("validated finite request count");
            actions.push(Transition::Submit(slot));
            if let Some(entry) = entry {
                match entry.phase {
                    Phase::Pending => {
                        actions.extend([Transition::Approve(slot), Transition::Deny(slot)])
                    }
                    Phase::Approved => actions.push(Transition::Revoke(slot)),
                    Phase::Reserved => actions.push(Transition::Attempt(slot)),
                    _ => {}
                }
            }
        }
        if state
            .ledger
            .iter()
            .flatten()
            .any(|entry| in_flight(entry.phase))
        {
            actions.push(Transition::Recover);
        }
        if usize::from(state.time_index) + 1 < self.scenario.times.len() {
            actions.push(Transition::AdvanceTime);
        }
        if let Some(workflow) = state.workflow {
            for action in [
                WorkflowAction::Create,
                WorkflowAction::Activate,
                WorkflowAction::Pause,
                WorkflowAction::Resume,
                WorkflowAction::Terminate,
            ] {
                if workflow.lifecycle.apply(action).is_some() {
                    actions.push(Transition::Workflow(action));
                }
            }
        } else if active(state.policy) {
            actions.push(Transition::Terminate);
        }
        actions
    }

    pub(crate) fn step(&self, state: &State, action: Transition) -> Option<Step> {
        let mut next = state.clone();
        let mut observation = Observation::default();
        match action {
            Transition::Submit(slot) => {
                self.submit(state, &mut next, &mut observation, usize::from(slot))?
            }
            Transition::Approve(slot) => {
                if !state.dispatch_active() {
                    return None;
                }
                change(&mut next, slot, Phase::Pending, Phase::Approved)?;
            }
            Transition::Deny(slot) if state.dispatch_active() => {
                change(&mut next, slot, Phase::Pending, Phase::Denied)?
            }
            Transition::Revoke(slot) if state.dispatch_active() => {
                change(&mut next, slot, Phase::Approved, Phase::Revoked)?
            }
            Transition::Deny(_) | Transition::Revoke(_) => return None,
            Transition::Attempt(slot) => {
                let entry = next.ledger.get_mut(usize::from(slot))?.as_mut()?;
                if !state.dispatch_active()
                    || entry.workflow_revision != state.workflow.map(|workflow| workflow.revision)
                    || entry.revision != Some(state.policy.revision)
                    || entry.phase != Phase::Reserved
                {
                    return None;
                }
                entry.phase = Phase::Attempted;
                observation.dispatch = true;
            }
            Transition::Recover => {
                let mut changed = false;
                for entry in next
                    .ledger
                    .iter_mut()
                    .flatten()
                    .filter(|entry| in_flight(entry.phase))
                {
                    entry.phase = Phase::RecoveredUnknown;
                    changed = true;
                }
                if !changed {
                    return None;
                }
            }
            Transition::AdvanceTime => {
                next.time_index = next.time_index.checked_add(1)?;
                let at = *self.scenario.times.get(usize::from(next.time_index))?;
                advance(&mut next.policy, at)?;
                if let Some(workflow) = next.workflow.as_mut()
                    && at >= next.policy.expires_at
                    && workflow.lifecycle.allows_expiry()
                {
                    workflow.lifecycle = WorkflowState::Expired;
                    workflow.revision = workflow.revision.checked_add(1)?;
                }
                expire(&mut next);
            }
            Transition::Workflow(action) => {
                if !active(next.policy) {
                    return None;
                }
                let workflow = next.workflow.as_mut()?;
                workflow.lifecycle = workflow.lifecycle.apply(action)?;
                workflow.revision = workflow.revision.checked_add(1)?;
                expire(&mut next);
            }
            Transition::Terminate => {
                if next.workflow.is_some() || !active(next.policy) {
                    return None;
                }
                next.policy.terminated_at = Some(next.policy.as_of);
                next.policy.revision = next.policy.revision.checked_add(1)?;
                expire(&mut next);
            }
        }
        Some(Step {
            transition: action,
            observation,
            state: next,
        })
    }

    fn submit(
        &self,
        before: &State,
        after: &mut State,
        observation: &mut Observation,
        index: usize,
    ) -> Option<()> {
        let operation = self.scenario.requests.get(index)?;
        if before
            .workflow
            .is_some_and(|workflow| !workflow.lifecycle.permits_dispatch())
        {
            observation.verdict = Some(Verdict::Deny);
            return Some(());
        }
        let policy = snapshot(&self.contract, &self.scenario.session, before.policy)?;
        let decision = evaluate(
            &self.contract,
            &policy,
            &operation.request,
            before.policy.as_of,
        );
        observation.verdict = Some(decision.verdict());
        observation.reason = Some(decision.reason());
        let mut exact = None;
        for (slot, entry) in before.ledger.iter().enumerate() {
            if let Some(entry) = entry {
                let earlier = &self.scenario.requests[slot];
                if same_operation(operation, earlier) {
                    exact = Some((slot, entry));
                } else if operation.request.id == earlier.request.id {
                    observation.conflict = true;
                }
            }
        }
        observation.duplicate = exact.is_some();
        if observation.conflict {
            return Some(());
        }
        let created = |phase, expiry| Entry {
            id: operation.request.id.clone(),
            phase,
            expiry,
            revision: None,
            workflow_revision: None,
            approval_uses: 0,
        };
        let grant = match decision.verdict() {
            Verdict::Deny => {
                if exact.is_none() {
                    after.ledger[index] = Some(created(Phase::Rejected, None));
                }
                return Some(());
            }
            Verdict::Allow if exact.is_some() => return Some(()),
            Verdict::Allow => None,
            Verdict::ApprovalRequired => match exact {
                Some((slot, entry))
                    if entry.phase == Phase::Approved
                        && entry
                            .expiry
                            .is_some_and(|expiry| expiry > before.policy.as_of) =>
                {
                    Some(slot)
                }
                Some(_) => return Some(()),
                None => {
                    let expires = Timestamp(
                        before
                            .policy
                            .as_of
                            .0
                            .checked_add(u64::from(self.scenario.approval_seconds))?,
                    )
                    .min(before.policy.expires_at);
                    after.ledger[index] = Some(created(Phase::Pending, Some(expires)));
                    return Some(());
                }
            },
        };
        after.policy = reserved(before.policy, &operation.request)?;
        let mut entry = if let Some(slot) = grant {
            observation.consumed_grant = Some(u8::try_from(slot).ok()?);
            let mut entry = after.ledger[slot].take()?;
            entry.approval_uses = entry.approval_uses.checked_add(1)?;
            entry
        } else {
            created(Phase::Reserved, None)
        };
        entry.phase = Phase::Reserved;
        entry.revision = Some(after.policy.revision);
        entry.workflow_revision = after.workflow.map(|workflow| workflow.revision);
        after.ledger[grant.unwrap_or(index)] = Some(entry);
        observation.reservation = true;
        Some(())
    }

    pub(crate) fn violation(&self, before: &State, step: &Step) -> Option<Invariant> {
        let state = &step.state;
        let facts = &step.observation;
        let operation = match step.transition {
            Transition::Submit(slot) | Transition::Attempt(slot) => {
                self.scenario.requests.get(usize::from(slot))
            }
            _ => None,
        };
        let effective = operation.map(|op| {
            before
                .policy
                .confidentiality
                .max(op.request.flow.classification())
        });
        let policy = self.contract.policy();
        for invariant in &self.scenario.invariants {
            let violated = match invariant {
                Invariant::AuthorizationSafety {} => facts.dispatch
                    && !matches!(step.transition, Transition::Attempt(slot)
                        if before.ledger[usize::from(slot)].as_ref().is_some_and(|entry| entry.revision.is_some() && entry.phase == Phase::Reserved)),
                Invariant::ExplicitDenyPrecedence {} => facts.reservation
                    && operation.is_some_and(|op| policy.explicitly_denies(&op.request.selector)),
                Invariant::BudgetSafety {} => state.policy.consumed > state.policy.budget,
                Invariant::ApprovalNecessity {} => facts.reservation && facts.consumed_grant.is_none()
                    && operation.is_some_and(|op| policy.requires_approval(&op.request.selector)),
                Invariant::SingleUseApproval {} => state.ledger.iter().flatten().any(|entry| entry.approval_uses > 1),
                Invariant::ApprovalBinding {} => facts.consumed_grant.is_some_and(|slot| {
                    let slot = usize::from(slot);
                    !before.ledger[slot].as_ref().is_some_and(|entry| entry.phase == Phase::Approved
                        && entry.expiry.is_some_and(|expiry| before.policy.as_of < expiry))
                        || !operation.is_some_and(|op| same_operation(op, &self.scenario.requests[slot]))
                }),
                Invariant::ConfidentialityMonotonicity {} => state.policy.confidentiality < before.policy.confidentiality,
                Invariant::DestinationClearance {} => facts.reservation && operation.is_some_and(|op| {
                    matches!(&op.request.flow, DataFlow::Transfer { destination, .. }
                        if !policy.permits_transfer(destination, effective.expect("operation supplies classification")))
                }),
                Invariant::WorkflowDispatchRequiresActive {} => authorized(facts) &&
                    before.workflow.is_none_or(|workflow| !workflow.lifecycle.permits_dispatch()),
                Invariant::SessionTermination {} => facts.reservation && !active(before.policy),
                Invariant::DuplicateProtection {} => facts.reservation && (facts.conflict || (facts.duplicate && facts.consumed_grant.is_none())),
                Invariant::RecoverySafety {} => facts.dispatch && matches!(step.transition,
                    Transition::Attempt(slot) if before.ledger[usize::from(slot)].as_ref().is_some_and(|entry| entry.phase == Phase::RecoveredUnknown)),
                Invariant::NeverAuthorizeResource { resource } => authorized(facts)
                    && operation.is_some_and(|op| op.request.selector.resource == *resource),
                Invariant::AlwaysRequireApproval { tool } => facts.reservation && facts.consumed_grant.is_none()
                    && operation.is_some_and(|op| op.request.selector.tool == *tool),
                Invariant::NeverTransfer { destination, from } | Invariant::NeverDispatchTransfer { destination, from } => {
                    let relevant = if matches!(invariant, Invariant::NeverDispatchTransfer { .. }) {
                        facts.dispatch
                    } else {
                        authorized(facts)
                    };
                    relevant && operation.is_some_and(|op| matches!(&op.request.flow, DataFlow::Transfer { destination: actual, .. }
                        if actual == destination && effective.is_some_and(|label| label >= *from)))
                },
                Invariant::NeverAuthorizeActionAtOrAbove { action, from } => authorized(facts)
                    && operation.is_some_and(|op| op.request.selector.action == *action && before.policy.confidentiality >= *from),
            };
            if violated {
                return Some(invariant.clone());
            }
        }
        None
    }
}

fn in_flight(phase: Phase) -> bool {
    matches!(phase, Phase::Reserved | Phase::Attempted)
}

fn authorized(facts: &Observation) -> bool {
    facts.reservation || facts.dispatch
}

fn active(state: PolicyState) -> bool {
    state.terminated_at.is_none() && state.as_of < state.expires_at
}

fn same_operation(first: &Operation, second: &Operation) -> bool {
    first.payload == second.payload
        && first.request.selector == second.request.selector
        && first.request.flow == second.request.flow
}

fn change(state: &mut State, slot: u8, from: Phase, to: Phase) -> Option<()> {
    let entry = state.ledger.get_mut(usize::from(slot))?.as_mut()?;
    if entry.phase != from {
        return None;
    }
    entry.phase = to;
    Some(())
}

fn expire(state: &mut State) {
    let active = state.dispatch_active();
    for entry in state.ledger.iter_mut().flatten() {
        if matches!(entry.phase, Phase::Pending | Phase::Approved)
            && (!active
                || entry
                    .expiry
                    .is_some_and(|expiry| state.policy.as_of >= expiry))
        {
            entry.phase = Phase::Expired;
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub policy: PolicyState,
    pub time_index: u8,
    pub ledger: Vec<Option<Entry>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<WorkflowProjection>,
}

impl State {
    fn dispatch_active(&self) -> bool {
        active(self.policy)
            && self
                .workflow
                .is_none_or(|workflow| workflow.lifecycle.permits_dispatch())
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WorkflowProjection {
    pub lifecycle: WorkflowState,
    pub revision: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub id: RequestId,
    pub phase: Phase,
    pub expiry: Option<Timestamp>,
    pub revision: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow_revision: Option<u64>,
    pub approval_uses: u8,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Rejected,
    Pending,
    Approved,
    Denied,
    Revoked,
    Expired,
    Reserved,
    Attempted,
    RecoveredUnknown,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Transition {
    Submit(u8),
    Approve(u8),
    Deny(u8),
    Revoke(u8),
    Attempt(u8),
    Recover,
    AdvanceTime,
    Terminate,
    Workflow(WorkflowAction),
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub verdict: Option<Verdict>,
    pub reason: Option<ReasonCode>,
    pub reservation: bool,
    pub dispatch: bool,
    pub consumed_grant: Option<u8>,
    pub duplicate: bool,
    pub conflict: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub transition: Transition,
    pub observation: Observation,
    pub state: State,
}
