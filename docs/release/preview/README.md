# Private preview documentation

The proposed next cohort is on hold. For WW-EVAL-01, start with the [M11 owner evaluation decision](m11-evaluation-decision.md), the [prospective distribution runbook](distribution-runbook.md) and the [evaluator start](evaluator-start.md). Use the [session guide](evaluator-session.md), [expected-results reference](expected-results.md), [support playbook](support-playbook.md), [friction register](friction-register.md), and [local feedback form](feedback.md) together.

## Historical WW-RC-02 readiness

**Purpose** Determine whether a named recipient can evaluate the reviewed candidate on an approved machine with synthetic data.

**Decision** The candidate is technically ready for the proposed scope. External access awaits the owner’s signed-off [authorization record](authorization.md). The reviewed binary source is frozen at `40cd623695e8f3a7c3bb2cbad84549a7134fa4a9` even when the documentation has a newer commit. There are no approved recipients or preview commitments in the WW-RC-01 [owner register](../review/owner-decisions.md).

## Evidence

| Check | Basis and result |
| --- | --- |
| Reviewed identity | Authenticated private main matched `40cd623695e8f3a7c3bb2cbad84549a7134fa4a9` at entry. The authenticated [Quality gates run](https://github.com/shikhar-sahay/writwell/actions/runs/49557027452) returned 11/11 successful jobs on that commit. |
| Archive retention | GitHub reported both approved-for-review artifact IDs as unexpired. The Linux wrapper expires December 29, 2026 at 14:03 UTC and the Windows wrapper at 14:06 UTC. Recheck private availability and exact digest immediately before any approved handoff. |
| Archive contents | Fresh `scripts/candidate.py verify` checks on the retained exact archives matched both inner SHA-256 values, commit, manifest-declared target and per-file manifests. Windows had 232 manifest files and Linux 234. |
| Windows first run | A fresh external extraction ran the packaged Python smoke and interactive setup. The smoke verified nine anchored receipts and three replay decisions, reproduced a depth-two counterexample and kept the independent upstream count at 2 during offline analysis. Explicit setup validation and MCP discovery exposed one synthetic tool. |
| Windows hands-on behavior | The targeted packaged Chromium scenario exercised real browser approval, interrupted recovery and offline analysis. It verified 18 receipts with upstream count 3 to 3 during offline work. A separate exercise on the bundled sample used local CLI approval, matched the guided counts, reopened the same state, verified 14 anchored receipts, and matched five replay decisions. |
| Linux execution | The exact artifact’s Ubuntu producer job supplies execution evidence. This task verified the Linux archive locally and used hosted logs for Linux execution. |
| Trust | Authenticated GitHub metadata and independently supplied expected inner hashes establish the reviewed file identity. Signed build provenance remains unverified. Both clean Windows rebuilds in WW-RC-01 matched workstation assets and differed in native binary digest. [Artifact assurance](../review/artifact-assurance.md) · [Reproducibility](../review/reproducibility.md) |

## Risks to control before access

| Risk | Owner responsibility and disposition |
| --- | --- |
| Authorization or redistribution rights unresolved | Choose named recipients and their platforms, confirm contributor and distribution rights, approve exact recipients, terms and artifacts in writing, and obtain each recipient’s acceptance. Keep third-party attribution and notices with the unmodified archive. [Redistribution review](../review/redistribution.md) |
| Name or license assumptions | Confirm the terms and use of the provisional product name for this particular preview. The [name review](../review/naming-review.md) and [license options](../review/license-options.md) leave publication clearance open. |
| Artifact substitution, expiry or lost provenance | Use identity-checked private access and a separate trusted confirmation for the expected digest. The owner must accept absent signed provenance or hold distribution until their provenance requirement is satisfied. Stop if the wrong bytes, platform or source is offered. |
| Tool side effects, credentials or sensitive evidence | Limit the cohort to dedicated local accounts or isolated machines and the bundled fixture. Keep operator credentials, state and private signing material local. Treat a possibly completed action as uncertain and reconcile its effect independently before considering any further call. [Recovery specification](../../specifications/execution-recovery.md) |
| Installation and interoperability | Use Windows x86-64 with its approved runtime or Ubuntu 24.04 x86-64. Provide an approved compatible stdio client for interactive evaluation. Allow the bundled smoke as the standalone installation check. [Installation guide](install.md) |
| Support, incident routing and retention unset | The owner names a coordinator and backup, staffed private channels, an evaluation window, evidence and deletion dates, and a stop and escalation procedure before granting access. [Reporting template](feedback.md) |

The release coordinator completes preparation by verifying archive identity, demonstrating the bounded workflow and recording any gaps. The owner decides whether to open access. The [exit record](exit.md) governs the result of an approved cohort.

| Material | Use |
| --- | --- |
| [Scope and authorization](authorization.md) | Owner records a go or hold decision |
| [Installation and verification](install.md) | Recipient checks prerequisites, verifies the archive and runs the packaged smoke |
| [Guided evaluation](evaluate.md) | Recipient runs the approved synthetic workflow and records observations |
| [Feedback and defect reporting](feedback.md) | Recipient submits a redacted report privately |
| [Exit criteria and decision record](exit.md) | Owner closes, pauses or returns the candidate to engineering |

For a new engineering package containing the toolkit, use the [synthetic preview toolkit](toolkit.md). WW-RC-02 frozen archives retain the evidence and procedures above. Package selection and access remain subject to the existing owner gate.

Internal operators can select an engineering package with the [candidate registry](candidates.md) and use [local diagnostics](diagnostics.md) and [local triage](triage.md). The frozen candidate record and owner HOLD remain in the release history. The proposed candidate is identified separately in the launch decision.
