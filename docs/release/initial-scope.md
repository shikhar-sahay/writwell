# Initial release feature scope

WW-M11-01 froze the supported scope for a prospective `v0.1.0` at exact accepted implementation `f661e41df739d17ca876fdd0ff0af87cea8ee1cb`. The designation is for release planning. Release naming, licensing, distribution and recipient authorization remain owner decisions. [Engineering acceptance](../engineering/handoffs/WW-M11-01.md)

| Classification | Capabilities and boundaries |
| --- | --- |
| Supported and included | Versioned execution contracts with exact selectors, default denial and explicit deny precedence. MCP tool discovery and tool execution through the gateway. Stdio and Streamable HTTP ingress and upstream on MCP `2026-07-28`, within the documented protocol subset. Session, optional workflow and context authority with hierarchical budgets, trusted confidentiality labels, request-bound single-use approvals, scoped operator authority, targeted revocation, and versioned server and policy registries. |
| Supported with explicit limitations | Signed receipt chains depend on a trusted verification key and independent checkpoints for completeness. Replay compares recorded and hypothetical decisions. Bounded verification explores a declared finite model and may return inconclusive. Native engineering targets are Windows x86-64 and Ubuntu 24.04 x86-64. Container acceptance covers one non-root instance with a dedicated persistent state volume. The authenticated loopback workstation administers the local owner. Existing registry operations select future context snapshots and preserve existing bindings. Supported HTTPS maintenance replaces a credential reference or explicit CA at the same configured endpoint, requires offline owner selection and a restart, and requires closing affected contexts. |
| Experimental | Synthetic preview automation, diagnostic export and the finite-model authoring workflow. They are intended for the documented local evaluation and require inspection before sharing generated reports. |
| Unsupported | Optional MCP capabilities outside the [compatibility matrix](../specifications/streamable-http.md), multi-owner writes, high availability, cluster orchestration, public internet-facing ingress, automatic redispatch after an ambiguous attempt, and comprehensive information-flow tracking. |
| Deferred beyond the initial release | Distributed ownership, hosted control planes, remote telemetry, general-purpose secret management, and broader transports or protocol capabilities. |

One gateway owns a state database and its signing identity at a time. A trusted host isolates the owner, protects configuration and credentials, controls deployment and establishes upstream identity. Application approval and transport authentication protect mediated operations. Host administrators and systems outside the gateway remain outside that boundary.

The gateway serializes governed operations per owner. The scoped model currently limits an owner to eight contexts, sixteen workflows, sixteen principals, thirty-two logins and ninety-six request records. Process diagnostics retain the latest thirty-two events per process. The offline verifier supports up to 16,384 receipts and browser export is separately bounded to 512 receipts. The [operational guide](../specifications/operational-maintenance.md) explains readiness, diagnostics and supported maintenance.

See the [threat model](../security/threat-model.md), [technical readiness dossier](readiness.md), and [owner authorization record](preview/authorization.md). Private evaluation remains **HOLD**.

## Remaining release considerations

| Classification | Item | Disposition |
| --- | --- | --- |
| Documented operational limitation | Restart-only rotation replaces transport authority after affected contexts close. A certificate or credential removed upstream may make rollback unavailable. | Use the verified maintenance sequence on the supported configuration. |
| Documented assurance limitation | The local host, deployed credential references and trust roots remain trusted. A valid receipt establishes a gateway record. A finite model has declared coverage and resource bounds. | Preserve an independent checkpoint. Record ambiguous effects for reconciliation. |
| Documented reliability limitation | Synthetic witness and resource campaigns cover repeated bounded scenarios. Long-lived production load and public network behavior have no acceptance claim. | Evaluate only the supported local scope and record concrete findings. |
| Owner-controlled provenance decision | Private CI records source and artifact identity. Signed build provenance and independent native rebuild equivalence are unestablished. | Obtain an explicit owner decision for the exact candidate and evaluator scope. |
| Owner-controlled publication decisions | Recipient consent, terms, licensing, redistribution, name clearance, support and retention remain open. Independent evaluation has not taken place. | Keep preview on HOLD and require a separate publication decision. |
| Deferred features | Live trust cutover, high availability, hosted control planes, public ingress and additional tools protocols. | Keep outside the initial release scope. |

An owner-authorized evaluation can lead to stabilization fixes within the supported scope. A candidate should go back to engineering for confirmed material security, correctness, installation or reliability defects. [Evaluation decision](preview/m11-evaluation-decision.md)
