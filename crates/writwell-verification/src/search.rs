use crate::model::{
    Bounds, Invariant, MAX_COUNTEREXAMPLE_BYTES, Model, Scenario, State, Step, Transition,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use writwell_evidence::{Bytes, SEMANTICS_VERSION, canonical, decode, hash};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    CounterexampleFound,
    NoCounterexampleWithinBounds,
    ExhaustiveForDeclaredFiniteModel,
    InconclusiveResourceLimit,
}

#[derive(Serialize)]
pub struct Report {
    pub status: Status,
    pub termination: &'static str,
    pub model_version: u16,
    pub semantics_version: u16,
    pub scenario: Bytes<32>,
    pub contract: String,
    pub requested_bounds: Bounds,
    pub effective_bounds: Bounds,
    pub reached_states: u32,
    pub explored_states: u32,
    pub explored_transitions: u32,
    pub max_reached_depth: u16,
    pub remaining_frontier: usize,
    pub checked_invariants: Vec<Invariant>,
    pub counterexample: Option<Counterexample>,
    pub limitations: &'static str,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Counterexample {
    pub identity: Bytes<32>,
    pub trace: CounterexampleTrace,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CounterexampleTrace {
    pub model_version: u16,
    pub semantics_version: u16,
    pub scenario: Scenario,
    pub scenario_identity: Bytes<32>,
    pub contract: String,
    pub invariant: Invariant,
    pub initial: State,
    pub steps: Vec<Step>,
    pub explanation: String,
}

struct Node {
    state: State,
    parent: Option<(usize, Transition)>,
    depth: u16,
}

pub fn check(model: &Model, effective: Bounds) -> Result<Report, String> {
    let requested = model.bounds();
    if !effective.valid()
        || effective.depth > requested.depth
        || effective.states > requested.states
        || effective.transitions > requested.transitions
    {
        return Err("effective bounds must be within the validated scenario bounds".into());
    }
    let mut report = Report {
        status: Status::ExhaustiveForDeclaredFiniteModel,
        termination: "frontier_empty",
        model_version: model.scenario.version,
        semantics_version: SEMANTICS_VERSION,
        scenario: model.identity,
        contract: model.contract_digest(),
        requested_bounds: requested,
        effective_bounds: effective,
        reached_states: 1,
        explored_states: 0,
        explored_transitions: 0,
        max_reached_depth: 0,
        remaining_frontier: 0,
        checked_invariants: model.scenario.invariants.clone(),
        counterexample: None,
        limitations: "Finite exact operations, atomic authorization, modeled time and logical dispatch only. Host effects, schedulers, cryptography and SQLite are outside this model.",
    };
    let mut nodes = vec![Node {
        state: model.initial.clone(),
        depth: 0,
        parent: None,
    }];
    let mut frontier = VecDeque::from([0]);
    let mut visited = HashSet::from([model.initial.clone()]);
    while let Some(index) = frontier.pop_front() {
        let depth = nodes[index].depth;
        if depth == effective.depth {
            // An enabled action at the boundary may lead to states or violations outside the search.
            if !model.actions(&nodes[index].state).is_empty() {
                report.status = Status::NoCounterexampleWithinBounds;
                report.termination = "depth_limit";
                report.remaining_frontier += 1;
            }
            continue;
        }
        report.explored_states = report
            .explored_states
            .checked_add(1)
            .ok_or("state count overflow")?;
        for action in model.actions(&nodes[index].state) {
            if report.explored_transitions >= effective.transitions {
                return Ok(exhaust(report, &frontier, "transition_limit"));
            }
            // The limit counts attempted actions, including blocked and duplicate transitions.
            report.explored_transitions += 1;
            let state = &nodes[index].state;
            let Some(step) = model.step(state, action) else {
                continue;
            };
            let child_depth = depth.checked_add(1).ok_or("depth overflow")?;
            if let Some(invariant) = model.violation(state, &step) {
                let mut actions = vec![action];
                let mut cursor = index;
                while let Some((previous, action)) = nodes[cursor].parent {
                    actions.push(action);
                    cursor = previous;
                }
                actions.reverse();
                report.counterexample = Some(build(model, &actions, invariant)?);
                report.status = Status::CounterexampleFound;
                report.termination = "invariant_violated";
                report.max_reached_depth = report.max_reached_depth.max(child_depth);
                report.remaining_frontier += frontier.len();
                return Ok(report);
            }
            if visited.contains(&step.state) {
                continue;
            }
            if report.reached_states >= effective.states {
                return Ok(exhaust(report, &frontier, "state_limit"));
            }
            visited.insert(step.state.clone());
            nodes.push(Node {
                state: step.state,
                parent: Some((index, action)),
                depth: child_depth,
            });
            frontier.push_back(nodes.len() - 1);
            report.reached_states += 1;
            report.max_reached_depth = report.max_reached_depth.max(child_depth);
        }
    }
    Ok(report)
}

fn exhaust(mut report: Report, frontier: &VecDeque<usize>, termination: &'static str) -> Report {
    report.status = Status::InconclusiveResourceLimit;
    report.termination = termination;
    report.remaining_frontier += frontier.len() + 1;
    report
}

fn build(
    model: &Model,
    actions: &[Transition],
    invariant: Invariant,
) -> Result<Counterexample, String> {
    let mut state = model.initial.clone();
    let mut steps = Vec::with_capacity(actions.len());
    for &action in actions {
        let step = model
            .step(&state, action)
            .ok_or("counterexample transition is unavailable")?;
        state = step.state.clone();
        steps.push(step);
    }
    let trace = CounterexampleTrace {
        model_version: model.scenario.version,
        semantics_version: SEMANTICS_VERSION,
        scenario: model.scenario.clone(),
        scenario_identity: model.identity,
        contract: model.contract_digest(),
        invariant,
        initial: model.initial.clone(),
        steps,
        explanation: "The final modeled transition violated the selected assertion.".into(),
    };
    let bytes = canonical(&trace).map_err(|error| error.to_string())?;
    if bytes.len() > MAX_COUNTEREXAMPLE_BYTES - 128 {
        return Err("counterexample exceeds the portable artifact bound".into());
    }
    Ok(Counterexample {
        identity: hash("writwell.verification.counterexample.v1", &bytes),
        trace,
    })
}

pub fn reproduce(bytes: &[u8]) -> Result<Counterexample, String> {
    let artifact: Counterexample =
        decode(bytes, MAX_COUNTEREXAMPLE_BYTES, 32_000).map_err(|error| error.to_string())?;
    let trace = &artifact.trace;
    if trace.model_version != trace.scenario.version || trace.semantics_version != SEMANTICS_VERSION
    {
        return Err("unsupported counterexample semantics".into());
    }
    let model = Model::new(trace.scenario.clone())?;
    if trace.steps.is_empty() || trace.steps.len() > usize::from(model.bounds().depth) {
        return Err("invalid counterexample depth".into());
    }
    let actions: Vec<_> = trace.steps.iter().map(|step| step.transition).collect();
    let regenerated = build(&model, &actions, trace.invariant.clone())?;
    if artifact != regenerated {
        return Err("counterexample trace does not reproduce".into());
    }
    let initial = &regenerated.trace.initial;
    let mut prior = initial;
    for (index, step) in regenerated.trace.steps.iter().enumerate() {
        let violation = model.violation(prior, step);
        let expected = (index + 1 == trace.steps.len()).then_some(&trace.invariant);
        if violation.as_ref() != expected {
            return Err(
                "counterexample does not violate the stated invariant at its final step".into(),
            );
        }
        prior = &step.state;
    }
    Ok(regenerated)
}
