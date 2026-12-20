# M11 independent evaluation decision

**WW-EVAL-01 decision remains HOLD.** Decide whether to authorize a small independent evaluation of the frozen implementation. The objective is to learn whether someone new to Writwell can install it, understand and adapt policy, inspect decisions and evidence, and identify a credible use case. No evaluator has participated. Complete a private copy of the [authorization form](authorization.md) before delivery.

## Proposed candidate and cohort

Recommend only implementation `f661e41df739d17ca876fdd0ff0af87cea8ee1cb`. All 12 required jobs passed. Both exact archives were independently verified against the registry, including native architecture, per-file manifest, dependency notices and the operational guide. The authenticated inventory showed both available on December 20, 2026. [Hosted acceptance](https://github.com/shikhar-sahay/writwell/actions/runs/50585242260) · [Verified registry](ww-m11-01-verified.json)

| Platform | Candidate | Private artifact ID | Inner archive SHA-256 | Hosted expiry (UTC) |
| --- | --- | ---: | --- | --- |
| Windows x86-64 | `m11-windows-f661e41df739` | 17349494753 | `fcd2078775f7bb1775d05bab0be5aba52af444b553518f6c492ce29a0179babc` | 2027-01-03 05:38:25 |
| Ubuntu 24.04 x86-64 | `m11-ubuntu-f661e41df739` | 17349453190 | `ed05d717f84d819c06f2025a973af5cd8b0fbbff63759c023e21d3f4cc7407a5` | 2027-01-03 05:35:17 |

Recheck availability and the exact digest immediately before any authorized delivery. If the hosted copy expires, use a privately retained copy only after verifying the same immutable identity. A replacement build needs a distinct identity and verification. CI records provenance. Signed build attestation and independent native reproducibility remain unestablished. The Ubuntu container is engineering acceptance evidence. The reviewer exercise uses the native archive.

Propose **one or two independent technical reviewers** selected by the owner. A developer or AI infrastructure practitioner evaluates installation and practical use. A security practitioner evaluates the claims and boundaries. One reviewer can cover both roles. Plan **45–90 minutes** of active work after prerequisites. This is qualitative feedback from a small cohort. [Evaluator start](evaluator-start.md) · [Session and independent policy task](evaluator-session.md)

Use only a verified native package, the bundled synthetic tools, and a trusted local browser. The exercise needs Python 3.13 or later and the supported native runtime libraries. The tour and offline commands need no development checkout, private CI account, or external service. MCP coverage is the documented 2026-07-28 tools subset, with loopback HTTP ingress and one SQLite owner. Trust the host and configured metadata. TLS authenticates the remote endpoint identity. HTTPS maintenance requires restart and closure of affected contexts. Ambiguous operations stay unresolved until independently reconciled. Evidence authenticates gateway records, and bounded checking reports the declared model and limits. Performance evidence is from local synthetic tests. [Frozen scope and limitations](../initial-scope.md)

Success means the reviewer verifies and installs the archive, operates the guided fixture, completes the independent policy comparison, explains the observed effects and limitations, identifies practical value and a barrier, and confirms cleanup. Use the unfilled scorecard. Review all feedback for private data and share only with permission through the agreed private route. Stop on unsafe isolation, integrity or evidence failure, unexplained accounting, unexpected effect, secret exposure, suspected serious security defect, or withdrawal. Stop submissions and reconcile ambiguous effects without retrying. [Scorecard and exit decision](exit.md) · [Feedback form](feedback.md) · [Support playbook](support-playbook.md) · [Distribution and stop procedure](distribution-runbook.md)

## Decisions before private evaluation

| Decision | Why and options | Suggested default |
| --- | --- | --- |
| GO or HOLD, reviewers, platform and exact candidate | Define who may use which verified package. Approve one or two named reviewers or retain HOLD. | Begin with one reviewer who covers both profiles, if available. Use only their approved native platform. |
| Scope, private-use rights, name and redistribution | Confirm the right to deliver the selected binary and notices under recipient terms. Limit use to synthetic loopback evaluation. Approve applicable terms or hold. | Keep notices intact, prohibit onward sharing, and approve the provisional name only for the evaluation. |
| Private delivery, independent checksum and provenance | Prevent substitution and verify the recipient. Approve a restricted delivery route and a separate authenticated digest and verifier route. Accept documented CI-only provenance or hold for stronger evidence. | Use expiring identity-checked access and a separately confirmed digest. Record provenance acceptance explicitly if acceptable. |
| Dates, access expiry and deletion | Bound access and local retention. Choose a window, access expiry and what the reviewer must delete or may retain. | Use a short named window and deletion after closure unless incident preservation is approved. |
| Support and security reporting | Give the reviewer a staffed route to resolve problems or stop safely. Name a coordinator and security escalation contact or hold. | Use separate ordinary and security routes, with a named escalation owner. |
| Feedback permission and handling | Define permissible results, manual delivery, consent and retention. Approve minimal redacted feedback or decline collection. | Request only the local questionnaire and reviewed redacted findings. |

No row above fills in an authorization field. Confirm exact private redistribution rights before sharing a binary. Public license selection, publication channels and public maintenance commitments are separate decisions. [Existing authorization form](authorization.md) · [Redistribution review](../review/redistribution.md)

## Proposed v0.1.0 release gate

1. Confirm the frozen supported scope and exact candidate identity, passing applicable engineering acceptance, accurate claims, usable installation instructions, limitations and dependency notices.
2. Complete and record the authorized independent evaluation. Resolve or explicitly disposition release-blocking security, correctness and installation findings. Use concrete reliability, usability and documentation findings for supported-scope stabilization. Defer unrelated feature requests.
3. Obtain owner-approved licensing and redistribution terms, publication method, naming, support and vulnerability-reporting arrangements and explicit final publication approval. Apply any owner-required provenance policy to the actual release bytes. [Publication checklist](../review/release-checklist.md)

The engineering candidate is ready for the proposed evaluation once authorized. Independent evidence and a public release decision are still pending.

## Unsent reviewer drafts

**Invitation draft**

Would you be interested in a voluntary, private technical evaluation of Writwell? It lets operators define which MCP tool calls an agent may make and inspect signed records of what the gateway decided and observed. We’d value your perspective on installation, the policy workflow, and whether it would help in a project like yours. Plan 45–90 minutes of hands-on time. You’ll need a supported Windows x86-64 or Ubuntu 24.04 x86-64 system, Python 3.13 or later, the listed native runtime and a local browser. The exercise uses only bundled synthetic data and tools. Please keep the materials private. If you choose to participate, we’ll provide the approved setup, a private problem-reporting route and instructions for optional redacted feedback. You can stop at any time.

**Handoff draft**

[Approved recipient], your evaluation window is [approved start, end and access expiry]. Obtain the exact [approved platform and candidate] through [approved package delivery method]. Use the commit, expected checksum and trusted verifier confirmation from [approved independent verification method] before extracting it. Follow the attached start and session guides. Use only the bundled synthetic fixture and follow [approved use, redistribution, retention and deletion terms]. Stop on an integrity, safety, accounting or privacy issue and report via [approved support and security contact]. Send feedback only under [approved feedback scope and route].
