# Private feedback and defect report

**Purpose** Give the release coordinator enough reproducible evidence to triage a problem while keeping participant or host data private. The participant submits the form through the owner-approved channel. The coordinator assigns an owner, confirms severity and records a disposition and completion date.

Prepare a local copy. Use only a coordinator-assigned participant reference, if authorized, and synthetic data. Submit manually only after the scope, consent, recipient and private route are approved.

| Field | Fill in |
| --- | --- |
| Participant reference and date | |
| Candidate commit, platform and archive SHA-256 or registry ID | |
| OS and architecture, VC runtime or glibc, and Python version | |
| MCP client, protocol and browser versions | |
| Digest match, installation difficulty and setup time | |
| Clarity of prerequisites, setup, gateway configuration and instructions | |
| Workstation usability, approval workflow and performance observations | |
| Evidence verification, replay and bounded verification comprehension | |
| Suggested improvement or follow-up | |
| Evaluation step and expected result | |
| Actual result, reproducibility and first occurrence | |
| Minimal numbered reproduction steps using the packaged fixture | |
| Before/after invocation counts, observed file existence, and receipt or replay status | |
| Redacted diagnostic excerpt or approved private evidence reference | |
| Severity proposal, affected step, workaround and whether evaluation is paused | |
| Policy and approval comprehension | Explain what the configured gateway covers, why the request was denied and why permission still needs exact resubmission. |
| Evidence, replay and verification comprehension | Explain independent checkpoint trust, an unknown execution, recorded versus hypothetical replay and what an inconclusive bound establishes. |
| Cleanup result and any approved retention | |
| Triage owner, follow-up date and disposition | Coordinator fills in |

Keep OAuth material, environment variables, terminal pairing codes, cookies, private signing keys, stored credentials, account paths, raw local identifiers and personal data out of reports. By default, send only results and redacted excerpts. Keep databases, full bundles, raw logs, resource labels and recordings private. Only share additional synthetic evidence through the coordinator’s specifically approved route. Keep dates and deletion policy from the authorization record.

Send ordinary usability, setup and installation issues to the named coordinator. If a denied, unapproved or reused call has an effect, evidence verification accepts unexpected trust, or access might have escaped scope, stop the exercise. Preserve the minimum evidence locally and contact the named security escalation owner. Keep the working copy untouched until the owner has decided how to reconcile unknown side effects. The coordinator acknowledges privately, records scope and severity, assigns remediation, and directs any retest or pause. The owner handles access suspension and resolves closure. [Security policy](../../../SECURITY.md) · [Disclosure proposal](../review/maintenance-disclosure.md)

## Synthetic data and consent

The fixture generates notes, invocation counts, a local contract, SQLite state, session credentials, a signing identity and verification reports. Keep raw state, keys, terminal output, evidence bundles and browser session data in the local evaluation workspace. After checking for private information, only the approved redacted report, minimal observations or a local issue draft are eligible for manual sharing. Redaction is allowlisted and cannot establish that a manually edited report is safe. No consent is inferred from preparing this form.

The owner chooses permitted archival and evidence retention options, dates, local deletion requirements and the approved contact before start. Preserve only necessary evidence for an incident within that scope and report it via the escalation route. Verify that each retained synthetic workspace is gone after guarded cleanup, then record authorized retention or deletion of the installation, archive and reports. [Support playbook](support-playbook.md) · [Owner decision](m11-evaluation-decision.md)

## WW-EVAL-01 reviewer questions

Answer in a few lines each. Record assisted steps candidly. The coordinator uses the [exit scorecard](exit.md) and keeps completed responses out of Git.

1. What did you expect Writwell to do before installation?
2. Was installation straightforward?
3. Where did you become confused or blocked?
4. Could you understand and adapt the execution policy without help?
5. Were authorization decisions understandable?
6. Was the operator workstation useful?
7. Did signed evidence add value? How?
8. Could you explain offline replay and distinguish its results from observed execution?
9. Which capability was most valuable?
10. Which limitation mattered most?
11. What would prevent adoption?
12. Did you observe unexpected behavior? Record the synthetic step and effect count if applicable.
13. Would you use Writwell in a relevant project? What for?
14. What is the single most important improvement you would recommend?
