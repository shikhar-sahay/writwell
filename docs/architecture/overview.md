# System architecture

The MCP 2026-07-28 stdio gateway uses durable authorization, single-use operator approvals, and conservative recovery. It commits signed evidence with operational state. The authenticated workstation operates the same local authority, and offline tools verify evidence, replay decisions, and check bounded scenarios.

The private candidate pairs the executable with a built workstation directory and a digest manifest. Installed execution resolves assets relative to the executable. [Package design](../release/packaging.md)

## Runtime and trust boundaries

```mermaid
flowchart LR
    Agent["Untrusted MCP client"] -->|"stdio JSON-RPC"| Protocol["Bounded protocol validation"]
    Operator["Trusted operator configuration"] --> Binding["Pinned tool binding + argument validation"]
    Protocol --> Binding
    Binding --> Eval["M1 contract evaluation"]
    Eval --> Reserve["SQLite reservation and execution intent"]
    Operator --> Auth["Authenticated local operator channel"]
    Auth --> Reserve
    Reserve --> Permit["Owned dispatch permit"]
    Permit -->|"stdio JSON-RPC"| Upstream["Supervised upstream process"]
    Upstream --> Result["Correlation + result validation"]
    Result --> Agent
```

1. The CLI loads strict configuration and compiles the selected contract. The runtime acquires the previously initialized SQLite authorization context and pins each configured binding against its upstream startup catalog.
2. The protocol layer validates the wire envelope and per-request metadata. The registry resolves the exact gateway name and derives the trusted server, tool, action, resource and flow from a validated argument object.
3. The runtime allocates a separate authorization identity and obtains explicit time from a trusted clock. Inside the SQLite write transaction, the same evaluator checks the current session revision. The successful commit is the **authorization linearization point**. It charges budget, commits any confidentiality increase, consumes a matched approval, and records intent.
4. After reservation, the gateway rechecks the upstream generation and pin. The authority rechecks session validity and revision and durably commits an attempt. Only then does the gateway construct the private, non-cloneable permit that owns the exact normalized arguments, the committed reservation and the checked upstream binding.
5. The transport makes one send attempt and correlates the response by generation and separate upstream request ID. The runtime validates the returned value and commits the observed outcome before emitting success or a tool error. Timeout, unexpected responses and connection loss carry uncertainty and retain the reservation. There is no automatic retry or refund.

MCP statelessness applies to the protocol envelope. In standalone mode, the operator binds the gateway process to its authorization session. In opt-in multi-context mode, the gateway resolves the session from the client's provisioned capability. Session identifiers convey no authority. The trusted clock anchors Unix time once at startup and advances it using monotonic elapsed time. Operational deadlines use Tokio's monotonic timer.

Direct children use explicit executable paths, argument vectors, a configured working directory and allowlisted environment inheritance. Each child has piped stdin and stdout and a drained stderr pipe. The supervisor closes the input and waits for a short grace period, then force-terminates and reaps the direct child within the remaining deadline. It invalidates the process generation on protocol or transport failures. A cancellation of the current request or downstream EOF stops gateway work and runs cleanup. Descendant processes are outside this lifecycle.

M10 adds a [transport boundary](../specifications/streamable-http.md) for stdio and Streamable HTTP. The durable attempt path and exclusive SQLite authority are shared. The authenticated operator interface stays separate.

## Crate dependencies

| Crate | Introduced | Responsibility and internal dependencies |
| --- | --- | --- |
| `writwell-core` | M1 | Validated domain values and normalized requests. |
| `writwell-contract` | M1 | Compilation, pure evaluation and in-memory session state. Uses core. |
| `writwell-mcp` | M2 | Strict bounded JSON-RPC messages and stdio framing. Uses the core JSON reader. |
| `writwell-runtime` | M2 | Trusted bindings, process supervision, authenticated operator service and dispatch permits. Uses core, contract, MCP and storage. |
| `writwell-cli` | M0 | Operator and offline analysis entry points. Uses core, contract, runtime, evidence, verification and API. |
| `writwell-storage` | M3 | SQLite authority, approvals, execution recovery and atomic receipt appends. Uses core, contract and evidence. |
| `writwell-evidence` | M4 | Canonical signed receipts, checkpoints and portable bundle verification. Uses core and typed contract verdicts. |
| `writwell-verification` | M4 | Baseline and counterfactual replay and finite invariant searches. Uses core, contract and evidence. |
| `writwell-api` | M5 | Authenticated loopback control plane and bounded jobs. Uses runtime, core, contract, evidence and verification. |

The React workstation reads and reviews live state through the control plane. The [MCP integration specification](../specifications/mcp-integration.md) records the wire subset and [gateway configuration](../specifications/gateway-configuration.md) defines the operator inputs and boundary limits.

## Workstation control plane

```mermaid
flowchart LR
    Browser["Same-origin React workstation"] -->|"loopback HTTP, operator session and CSRF"| API["writwell-api"]
    API -->|"mutually authenticated operator protocol"| Owner["Gateway SQLite owner"]
    Owner --> State["Durable authorization and signed evidence"]
    API -->|"bounded artifact jobs"| Analysis["Contract, evidence, replay and bounded verification"]
```

The browser authenticates with a local session cookie that carries no MCP authority. The workstation server delegates live decisions and reads over the existing owner channel and, when launched in scoped mode, uses the verified operator login loaded at startup. It hosts the frontend, tracks committed updates and runs resource-bounded analysis. Gateway disconnects suspend live operations and preserve selected-artifact workflows. See the [ownership decision](decisions/0008-workstation-owner-boundary.md) and [operator API](../specifications/operator-api.md).

## Evidence and offline analysis

```mermaid
flowchart LR
    Request[Validated MCP request] --> Evaluation[Contract evaluator]
    Evaluation --> Reservation[SQLite reservation and receipts]
    Key[Protected signing identity] --> Reservation
    Reservation --> Attempt[Committed attempt and receipt]
    Key --> Attempt
    Attempt --> Tool[Supervised upstream]
    Tool --> Outcome[Committed observed outcome and receipt]
    Outcome --> Bundle[Offline portable bundle]
    Checkpoint[Independently retained key and checkpoint] --> Verifier[Offline evidence verifier]
    Bundle --> Verifier
    Verifier --> Replay[Offline baseline and counterfactual replay]
    Scenario[Finite scenario] --> Checker[Offline bounded checker]
```

Replay and the checker use the contract evaluator and reservation calculation through a dispatch-free dependency graph. See [evidence](../specifications/evidence.md) and [verification](../specifications/verification.md).

## Persistence and failure boundaries

M3 reservations and normalized request identities survive gateway restart. Recovery marks unfinished records unknown and preserves consumed budget and approvals. The [durable authorization specification](../specifications/durable-authorization.md) defines ownership and transactions. A policy verdict, atomic reservation, dispatch attempt and observed result carry different meanings. Once a send may have occurred, timeout or termination cannot establish whether the upstream performed side effects. Direct tool access, malicious executable behavior and upstream resource interpretation remain deployment risks. See the [threat model](../security/threat-model.md).

[M7 workflows](../specifications/workflow-security-model.md) extend the same gateway authority. The existing pinned multi-upstream supervisor dispatches only after the workflow-aware reservation and attempt commits.

## Managed configuration authority

The SQLite owner persists an immutable revision catalog, reusable snapshot descriptors, a future-context default and a one-time binding. It reconstructs the registry against signed history. Existing supervisors perform discovery and dispatch through the same trusted pin and permit path. See [managed configuration](../specifications/managed-configuration.md).

## Multi-context authority

The [M9 authority](../specifications/multi-context-authority.md) resolves
each session's capability, scoped operator roles, and hierarchical accounting under one exclusive SQLite lock. Multiple sessions and workflows share that owner. The gateway admits one governed operation at a time, with independent policy and lifecycle checks for each request. Reservations and final attempts use the same signed transaction and dispatch boundary.

[Operational maintenance](../specifications/operational-maintenance.md) uses the same exclusive owner and records deployment selections with signed registry transitions. HTTPS changes require a restart and a matching launch configuration. The immutable bootstrap remains bound to the database. Contexts affected by replacement trust must close before selection. Process observations support diagnosis alongside the authoritative ledger.
