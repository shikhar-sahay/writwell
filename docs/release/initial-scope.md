# Proposed initial release scope

WW-M11-01 uses this scope to evaluate a prospective `v0.1.0`. Feature freeze requires the M11 acceptance evidence. Release naming, licensing, distribution and recipient authorization remain owner decisions.

| Classification | Capabilities and boundaries |
| --- | --- |
| Supported and included | Versioned execution contracts with exact selectors, default denial and explicit deny precedence. MCP tool discovery and tool execution through the gateway. Stdio and Streamable HTTP ingress and upstream on MCP `2026-07-28`, within the documented protocol subset. Session, optional workflow and context authority with hierarchical budgets, trusted confidentiality labels, request-bound single-use approvals, scoped operator authority, targeted revocation, and versioned server and policy registries. |
| Supported with explicit limitations | Signed receipt chains depend on a trusted verification key and independent checkpoints for completeness. Replay compares recorded and hypothetical decisions. Bounded verification explores a declared finite model and may return inconclusive. Native engineering targets are Windows x86-64 and Ubuntu 24.04 x86-64. Container acceptance covers one non-root instance with a dedicated persistent state volume. The authenticated loopback workstation administers the local owner. Existing registry operations select future context snapshots and preserve existing bindings; M11 maintenance changes require their own verification. |
| Experimental | Synthetic preview automation, diagnostic export and the finite-model authoring workflow. They are intended for the documented local evaluation and require inspection before sharing generated reports. |
| Unsupported | Optional MCP capabilities outside the [compatibility matrix](../specifications/streamable-http.md), multi-owner writes, high availability, cluster orchestration, public internet-facing ingress, automatic redispatch after an ambiguous attempt, and comprehensive information-flow tracking. |
| Deferred beyond the initial release | Distributed ownership, hosted control planes, remote telemetry, general-purpose secret management, and broader transports or protocol capabilities. |

One gateway owns a state database and its signing identity at a time. A trusted host isolates the owner, protects configuration and credentials, controls deployment and establishes upstream identity. Application approval and transport authentication protect mediated operations. Host administrators and systems outside the gateway remain outside that boundary.

See the [threat model](../security/threat-model.md), [technical readiness dossier](readiness.md), and [owner authorization record](preview/authorization.md). Private evaluation remains **HOLD**.
