# System architecture

M2 mediates MCP 2026-07-28 tools over local stdio. The offline contract commands and static workstation continue to use the established project boundaries.

## Runtime and trust boundaries

```mermaid
flowchart LR
    Agent["Untrusted MCP client"] -->|"stdio JSON-RPC"| Protocol["Bounded protocol validation"]
    Operator["Trusted operator configuration"] --> Binding["Pinned tool binding + argument validation"]
    Protocol --> Binding
    Binding --> Eval["M1 contract evaluation"]
    Eval --> Reserve["Atomic reservation in operator-bound session"]
    Reserve --> Permit["Owned dispatch permit"]
    Permit -->|"stdio JSON-RPC"| Upstream["Supervised upstream process"]
    Upstream --> Result["Correlation + result validation"]
    Result --> Agent
```

1. The CLI loads strict configuration and compiles the selected contract. The runtime creates one in-memory authorization session and pins each configured binding against the startup catalog of its supervised process.
2. The protocol layer validates the wire envelope and per-request metadata. The registry resolves the exact gateway name and derives the trusted server, tool, action, resource and flow from a validated argument object.
3. The runtime allocates a separate authorization identity and obtains explicit time from a trusted clock. It uses the M1 session API with the current revision. The successful atomic mutation is the **authorization linearization point**. It spends one slot and commits any confidentiality increase before dispatch.
4. Only a successful reservation constructs the private, non-cloneable permit. It owns the exact normalized argument value, the reservation's request and session identity, contract digest and revision, and the upstream binding fingerprint and generation. The dispatch boundary checks session validity, revision, request ID, and upstream health and pin before consuming the permit.
5. The transport makes one send attempt and correlates the response by generation and separate upstream request ID. The runtime validates the returned value before emitting success or a tool error. Timeout, unexpected responses and connection loss carry uncertainty and retain the reservation. There is no automatic retry or refund.

MCP statelessness applies to the protocol envelope. The process-bound Writwell authorization session is operator-owned, and the client cannot select it. The trusted clock anchors Unix time once at startup and advances it using monotonic elapsed time. Operational deadlines use Tokio's monotonic timer.

Direct children use explicit executable paths, argument vectors, a configured working directory and allowlisted environment inheritance. Each child has piped stdin and stdout and a drained stderr pipe. The supervisor closes the input and waits for a short grace period, then force-terminates and reaps the direct child within the remaining deadline. It invalidates the process generation on protocol or transport failures. A cancellation of the current request or downstream EOF stops gateway work and runs cleanup. Descendant processes are outside this lifecycle.

## Crate dependencies

| Crate | Introduced | Responsibility and internal dependencies |
| --- | --- | --- |
| `writwell-core` | M1 | Validated domain values and normalized requests. |
| `writwell-contract` | M1 | Compilation, pure evaluation and in-memory session state. Uses core. |
| `writwell-mcp` | M2 | Strict bounded JSON-RPC messages and stdio framing. Independent of policy. |
| `writwell-runtime` | M2 | Trusted bindings and schema pins, process supervision, dispatch permits. Uses core, contract and MCP. |
| `writwell-cli` | M0 | Operator entry points and stdio service. Uses core, contract and runtime. |
| `writwell-storage` | Planned M3 | Durable state and transactions. |
| `writwell-evidence`, `writwell-verification` | Planned M4 | Evidence, independent validation and shared-semantics replay. |
| `writwell-api` | Planned M5 | Authenticated local operator control plane. |

The React workstation displays static implementation status. The [MCP integration specification](../specifications/mcp-integration.md) records the wire subset and [gateway configuration](../specifications/gateway-configuration.md) defines the operator inputs and boundary limits.

## Persistence and failure boundaries

M2 reservations and request identities live in one process. Durable SQLite transactions and crash recovery remain M3. A policy verdict, atomic reservation, dispatch attempt and observed result carry different meanings. Once a send may have occurred, timeout or termination cannot establish whether the upstream performed side effects. Direct tool access, malicious executable behavior and upstream resource interpretation remain deployment risks. See the [threat model](../security/threat-model.md).
