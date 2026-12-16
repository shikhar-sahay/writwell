# Owner launch decision

**Default decision HOLD.** A candidate recommendation is engineering input for the owner. Every unresolved entry remains **Not authorized**. Record a decision and any consent in the approved private system using the [authorization record](authorization.md).

## Recommendation

Consider the **WW-PREVIEW-03 engineering candidate** built from `764d2ca17bd7ff376c9006f703d82974c5577ab0`. It corrects the browser-incompatible port observed in rehearsal. Both platform packages passed [the exact hosted matrix](https://github.com/shikhar-sahay/writwell/actions/runs/49880284317) and independent offline inspection. Select one verified package per authorized evaluator. The [verified registry](ww-preview-03-verified.json) holds the full commit and per-file manifest identifiers. The prior [WW-PREVIEW-02 records](ww-preview-02-verified.json) remain historical.

| Platform | Candidate ID | Inner archive SHA-256 |
| --- | --- | --- |
| Windows x86-64 | `preview03-windows-764d2ca17bd7` | `3c3da9e808978457102630da06b8661a99026be1d5ded41e21648d99999b833b` |
| Ubuntu 24.04 x86-64 | `preview03-ubuntu-764d2ca17bd7` | `6f2d7429ee6580c360ed384c0be25bedafd737c0c314414c9503831999e8665f` |

| Consideration | Proposed WW-PREVIEW-03 | Frozen WW-RC-02 |
| --- | --- | --- |
| Compatibility | Windows x86-64 and Ubuntu 24.04 x86-64, with platform-specific checks | Same platform family with its own reviewed exact archives and installation guide |
| Evaluator workflow | Package doctor, setup, smoke, authenticated tour, recovery, replay and bounded verification | Original standalone demo and manual MCP client exercise |
| Reliability and support | Browser-compatible port selection, structured redacted diagnostics, guarded cleanup and local triage | Baseline smoke and packaged browser evidence with the original guided procedure |
| Evidence and trust | Per-platform commit-bound checksums, manifests and hosted records required | Frozen digests and archival CI evidence |
| Status | Engineering-only | Frozen reviewed binary reference |

Keep the frozen candidate and prior registry entries intact. Artifact availability must be rechecked before any later authorized handoff. CI recording, artifact integrity, independently signed build provenance and legal clearance each require their own evidence.

## Cohort scope for consideration

Propose one or two owner-selected named evaluators. Each uses one explicitly approved supported host, the bundled synthetic fixture and a local browser. Access has start and end dates chosen by the owner. No redistribution, real accounts, personal or production inputs, or automatic telemetry are in scope. Require local cleanup and separately authorized manual redacted feedback. Apply the stop and rollback rules in the [unexecuted runbook](distribution-runbook.md).

## Decision checklist

| Field the owner completes | Default |
| --- | --- |
| GO or HOLD, approval reference, exact candidate and platform digests | **Not authorized** |
| Named evaluator identities, cohort limit and verified host per person | **Not authorized** |
| Identity-checked private delivery mechanism and independent metadata and verifier route | **Not authorized** |
| Rights, private-use terms, notices and onward redistribution prohibition | **Not authorized** |
| Permitted use of the Writwell name | **Not authorized** |
| Acceptance of the recorded signed provenance and native rebuild limitations | **Not authorized** |
| Named coordinator, backup, confidential security route and escalation owner | **Not authorized** |
| Start, end, revocation and archive and evidence retention or deletion choices | **Not authorized** |
| Consent to collect selected, manually reviewed redacted feedback and permitted fields | **Not authorized** |
| Termination conditions, incident handling, local cleanup confirmations and exit decision | **Not authorized** |

Technical rehearsal evidence and artifact integrity can support a decision. Legal and redistribution readiness, support staffing, provenance policy and explicit recipient authorization remain open. Without a recorded authorization covering all fields, hold access. [Exit criteria](exit.md) · [Feedback and data handling](feedback.md)
