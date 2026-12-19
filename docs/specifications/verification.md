# Bounded authorization verification

M10 context scenarios can include the [transport-generation model](streamable-http.md#offline-analysis-and-workstation) for ingress parity and stale permit checks.

The checker explores a finite declared authorization model using the production contract compiler, deterministic evaluator and shared reservation accounting. The offline verification crate has no process, network, database, or transport dependency.

## Scenario format

A strict JSON scenario contains version 1, one embedded AEC YAML contract, a session identifier, one to sixteen ascending Unix timestamps, an approval lifetime of one to 300 seconds, one to sixteen operations, named invariants and bounds. The session starts at the first time with an empty ledger, zero budget consumed and public confidentiality. An operation contains a validated request and an unsigned 8-bit symbol representing a finite argument commitment. Its exact identity combines the selector, flow and that symbol. Request IDs can deliberately coincide to model conflicts. File and parser bounds are 128 KiB, depth 32 and 8,000 nodes.

The model reuses the contract's allowed, denied, and approval-required verdicts, trusted destination clearance and lifetime. It models submitting competing or incompatible requests, challenge creation, approval, denial, revocation and expiry, single-use consumption, reservation, logical dispatch attempt, termination, and atomic recovery of all unfinished executions in the modeled ledger. The scheduler can advance only to the next listed time. Deduplication includes the entire policy state, the time index, and all finite ledger entries, including original IDs, phase, expiry, reservation revision and approval-use count. One session, one contract and immutable bindings are fixed within a scenario. Session/contract isolation outside that finite model is covered by storage and real MCP tests.

An authorization mutation represents one atomic step. A logical attempt checks the current revision, active session and existing reservation. Recovery marks operations unknown and never schedules a send. Upstream results and side effects, SQLite locks, real scheduling, cryptography, external agents and host containment are outside the model. The code checks operational transition facts, plus independent policy assertions that can fail on a syntactically correct but over-permissive contract.

## Invariants

The built-in kinds cover authorization safety, explicit-deny precedence, budget safety, approval necessity, single-use approval, exact approval binding, confidentiality monotonicity, destination clearance, inactive sessions, duplicate/conflicting requests, and recovery safety. Operator properties can forbid an exact resource, require approval for a named tool, prohibit a selected classification threshold to a destination, or forbid an action at or above a modeled session confidentiality threshold. The scenario accepts declared property types only.

## Search and reproduction

Breadth-first search uses scenario declaration order, deterministic transition order and a full-state visited set. It stores parent edges to regenerate a shortest counterexample in that explored transition model. Maximum supported depth is 32, reached states 50,000 and action attempts 500,000. The effective limits can be lower than the declared limits. Action attempts include disabled and duplicate transitions. The report distinguishes depth-bounded exploration, exhaustion of the explored finite frontier, resource limits and counterexamples. A state or transition limit yields an explicit inconclusive result. No result generalizes to unseen inputs or behavior outside the declared abstraction.

A portable counterexample embeds the scenario, contract and scenario commitments, semantics versions, invariant, initial state, ordered actions and resulting states, and an artifact commitment. `verify reproduce` independently regenerates the transitions and checks the claimed invariant at the final step. It requires no gateway or evidence database. The checker returns 5 for a counterexample, 4 for a resource limit, 3 for invalid input, and 0 for a completed bounded or exhaustive search without a counterexample.

Example from the repository root:

```sh
cargo build --locked -p writwell-cli
target/debug/writwell verify check --scenario verification/examples/sensitive-transfer.json --out counterexample.json --json
target/debug/writwell verify reproduce --counterexample counterexample.json --json
```

On Windows use `target\debug\writwell.exe`. The checked scenario deliberately permits a transfer that violates the supplied operator assertion. See [trace replay](replay.md) for recorded history analysis.

[Workflow scenario version 2](workflow-verification.md) extends the finite model with the authorized lifecycle and cross-tool transfer properties.

## Managed configuration model

Scenario version 3 adds `management: {server, alternate_contract}` and finite enable, disable, activate, rollback and stale-edit transitions. The model keeps one pinned workflow, projects administrative gating onto the selected server and checks accounting continuity, revision safety and dispatch suppression. The authoritative contract evaluator still decides requests. Finite exploration does not validate the native process supervisor, SQLite, operating system, or arbitrary deployments. See [managed configuration](managed-configuration.md).

## Multi-context finite checker

The dedicated context checker explores two sessions at fixed synthetic time
with the shared authority reducer. Bounded grant scope, budget, revocation,
operator permission and confidentiality checks model logical attempts. Hashing
a declared scenario or reproducing a shortest trace makes no claim about
SQLite, process effects or unrestricted behavior. See the [M9 handoff](../engineering/handoffs/WW-M9-01.md).
