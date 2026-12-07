# Product specification

## Problem and audience

Tool availability grants a technical capability. Operators still need a way to express whether a particular resource and action are authorized for an agent task. Writwell targets local MCP operators, application integrators and security engineers who can control tool routing and define explicit authority before execution.

## Product and workflows

An Agent Execution Contract (AEC) is a versioned policy artifact. An operator selects the contract, starts a mediated session with configured upstreams, and reviews exceptional requests when approval applies. The agent selects its own sequence of tool calls. An investigator verifies the recorded decision and outcome, compares an alternative contract over the observed trace, or checks a stated invariant within explicit exploration bounds.

## MVP acceptance

| Capability | Acceptance |
| --- | --- |
| Scoped authority | An operator can compile a contract against a pinned tool catalog and determine the same result from the same normalized request and state. |
| Stdio mediation | A real external client can discover and call a supported upstream tool through Writwell. A counting fixture observes zero calls for denied, malformed or unsupported requests. |
| Stateful decisions | Parallel requests cannot overspend a session budget. Approval is one-use, context-bound and remains consumed after restart. |
| Evidence | An independent verifier can validate receipts against configured keys and trusted checkpoints, and report tampering or unsupported verification conditions. |
| Replay | Comparing two revisions identifies the first differing decision or pre-dispatch state transition and marks any unsupported suffix. |
| Invariants | The verifier returns a bounded result with its limits or a concrete abstract counterexample trace. |

M0 delivered documentation and developer scaffolding. M1 added strict compilation, offline deterministic evaluation and in-memory controls over a typed request projection. M2 mediates a restricted MCP tools surface over local stdio and enforces atomic reservations before upstream dispatch. M3 persists authorization and execution state and supplies a separate authenticated local CLI for approval and outcome review. M4 signs mediated security events, verifies portable evidence offline, and provides deterministic replay and bounded invariant analysis. M5 connects an authenticated local workstation to the gateway and provides signed evidence inspection, replay and bounded verification in the browser. The MVP is local, uses stdio mediation and finite, typed constraints, and requires no model service. Host confinement, arbitrary MCP transports and methods, semantic prompt-injection detection, and general-purpose data provenance are outside MVP scope.

## Terminology

- **Operator** configures trusted upstream identities and grants authority through a contract.
- **Mediated action** is a supported request accepted by the runtime boundary for possible dispatch.
- **Decision** is the policy outcome on a request and a specified state snapshot.
- **Execution outcome** is what the runtime observed after dispatch, including uncertainty.
- **Receipt** is a planned signed record or chained record anchored by a signed checkpoint.
- **Invariant** is a supported property of the bounded state model.
