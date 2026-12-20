# M11 independent evaluation decision

**Current decision HOLD.** This record prepares an owner decision. Enter decisions in a private copy of the [authorization form](authorization.md). Unresolved entries remain **Not authorized**. No evaluator has been granted access.

Proposed scope is one or two owner-selected evaluators on an explicitly approved Windows x86-64 or Ubuntu 24.04 x86-64 host. Use the existing [evaluator start guide](evaluator-start.md), [synthetic session](evaluator-session.md), [operator maintenance guide](../../specifications/operational-maintenance.md), and [support playbook](support-playbook.md). Evaluate contract-governed MCP tools, approvals, recovery, evidence verification, replay, bounded analysis and restart-only HTTPS maintenance. Use bundled synthetic fixtures and local loopback accounts. Avoid personal data, production secrets and third-party services. Review any locally generated feedback before sharing it through an owner-approved channel.

Approve the named evaluators and platforms, exact archive identities, private delivery and independent checksum channels, private-use and redistribution terms, product name use, provenance limitations, contacts, evaluation and access expiry dates, retention and deletion, synthetic data restrictions, and permission to collect redacted feedback. The existing [authorization form](authorization.md) records each decision separately.

Stop evaluation on suspected artifact substitution, unauthorized activity, unexpected effect, secret exposure, evidence verification failure or unsafe cleanup. Suspend further distribution and record the incident using the approved procedure. The [distribution runbook](distribution-runbook.md) and [exit criteria](exit.md) govern the prospective decision.

## Candidate for owner consideration

Consider only the exact M11 engineering candidate built from `f661e41df739d17ca876fdd0ff0af87cea8ee1cb`. It passed the [required hosted matrix](https://github.com/shikhar-sahay/writwell/actions/runs/50585242260) and independent archive verification on both platforms. The [verified registry](ww-m11-01-verified.json) contains the full manifest, build and platform identities for independently checking a recipient's selected archive.

| Platform | Candidate | Inner archive SHA-256 |
| --- | --- | --- |
| Windows x86-64 | `m11-windows-f661e41df739` | `fcd2078775f7bb1775d05bab0be5aba52af444b553518f6c492ce29a0179babc` |
| Ubuntu 24.04 x86-64 | `m11-ubuntu-f661e41df739` | `ed05d717f84d819c06f2025a973af5cd8b0fbbff63759c023e21d3f4cc7407a5` |

Private acceptance has CI-recorded provenance. Signed build attestation and independent native reproducibility remain unestablished. The owner must approve the exact recorded candidate and independently communicate the expected SHA-256. Existing evaluator guides retain their historical cohort recommendations. During future authorized evaluation, substitute only the independently verified M11 source, registry and checksum from this record.
