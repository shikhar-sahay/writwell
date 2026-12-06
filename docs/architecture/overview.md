# System architecture

M1 includes a CLI, validated core values, a contract compiler and pure evaluator, in-memory session state and the static workstation. The diagrams describe the planned mediated runtime.

## System context

```mermaid
flowchart LR
    Agent["MCP client"] -->|"stdio requests"| Boundary["Writwell mediation boundary"]
    Boundary -->|"Authorized calls"| Tools["Configured upstreams"]
    Operator -->|"Contract and decisions"| Boundary
    Boundary -->|"Evidence export"| Verifier["Offline verifier"]
```

## Planned components

```mermaid
flowchart TB
    UI["Operator workstation"] --> API["Local control plane"]
    API --> Runtime["MCP runtime"]
    Runtime --> Contract["Contract compiler and evaluator"]
    Runtime --> Store["Transactional SQLite state"]
    Runtime --> Evidence["Evidence writer"]
    Verify["Offline replay and checker"] --> Contract
    Verify --> Evidence
```

## Request lifecycle

1. The runtime accepts a supported, bounded request over its client-facing transport. It maps it to the operator-assigned session and normalizes the registered tool identity, arguments and schema fingerprint.
2. The shared evaluator produces a deterministic result over contract, request and state. A denial, validation failure or pending approval returns a typed result before any upstream call.
3. The runtime uses a short write transaction to confirm the current contract and reservation inputs, consume an approval where applicable, reserve budget, and persist dispatch intent.
4. The runtime sends the exact validated arguments and matches the upstream result. It records the decision and observed outcome separately. If the request may have been sent before a crash, the outcome is unknown and the runtime does not automatically retry it.
5. The operator reads a scoped view of sessions and evidence. Offline verification and replay consume exported, versioned records.

## Trust boundaries and sensitive interfaces

MCP client input and upstream responses cross separate untrusted boundaries. The runtime controls which processes are launched and which requests cross each connection. Operator configuration, upstream executable identity, database permissions and signing keys are trusted according to the [threat model](../security/threat-model.md). The local control plane is a separate privileged boundary. UI state provides display and input, with authorization enforced by the control plane or runtime.

Sensitive interfaces include contract activation, server configuration, request normalization, approval consumption, dispatch and receipt export. Writwell's decision covers the mediated request. Out-of-band actions and upstream side effects remain dependent on the deployment.

## Crate boundaries

| Crate | Introduction | Responsibility and planned direct internal dependencies |
| --- | --- | --- |
| `writwell-cli` | M0 | Executable. Calls core and contract for offline commands. |
| `writwell-core` | M1 | Shared identity and normalized request values. No internal dependency. |
| `writwell-contract` | M1 | Parse, compile, evaluate and reserve budget in memory. Depends on core. |
| `writwell-runtime` | M2 | Transport and authorization orchestration. Depends on core and contract, then storage and evidence as they ship. |
| `writwell-storage` | M3 | Schema, transactions and durable state. Depends on core. |
| `writwell-evidence` | M4 | Record construction and independent verification. Depends on core. Runtime and storage own persistence integration. |
| `writwell-verification` | M4 | Replay and bounded evaluation. Depends on contract, evidence and core. |
| `writwell-api` | M5 | Authenticated operator control plane. Depends on runtime and query-facing interfaces. |

The implemented Rust dependency graph is CLI to contract and core, and contract to core. The core crate owns validated values. The contract crate owns deterministic policy and atomically reserves against the current revision under a per-session mutex. The CLI evaluates an initial snapshot with a caller-supplied time. Future runtime code will coordinate trusted tool bindings, persistence and evidence.

## Persistence, concurrency and failures

The M1 store retains identities and accepted requests within a single process and has no restart recovery. A policy decision, a live reservation and an execution outcome carry separate meanings. SQLite is the planned local authority for session revisions, approvals, reservations and dispatch intents. Use transactional compare-and-update and uniqueness constraints around mutable authority. Serialize competing mutations per session within short transactions, release database locks before upstream I/O, and reconcile unresolved intents on restart. Limits, migrations and busy behavior require integration tests. Failure before durable intent stops dispatch. Failure after possible send records uncertainty when storage recovers. Receipt finalization and dispatch have different failure modes, and the product must surface the difference.
