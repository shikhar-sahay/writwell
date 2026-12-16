# Private feedback and defect report

**Purpose** Give the release coordinator enough reproducible evidence to triage a problem while keeping participant or host data private. The participant submits the form through the owner-approved channel. The coordinator assigns an owner, confirms severity and records a disposition and completion date.

Copy into the approved private reporting system. Use the assigned participant reference and synthetic data only.

| Field | Fill in |
| --- | --- |
| Participant reference and date | |
| Candidate commit and platform artifact ID | |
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
| Comprehension and feedback | Explain exact request approval, expected denial effects, unknown recovery, and the difference between an anchored receipt and a hypothetical replay. Identify one point that confused you or confirm which instruction worked. |
| Triage owner, follow-up date and disposition | Coordinator fills in |

Keep OAuth material, environment variables, terminal pairing codes, cookies, private signing keys, stored credentials, account paths, raw local identifiers and personal data out of reports. By default, send only results and redacted excerpts. Keep databases, full bundles, raw logs, resource labels and recordings private. Only share additional synthetic evidence through the coordinator’s specifically approved route. Keep dates and deletion policy from the authorization record.

Send ordinary usability, setup and installation issues to the named coordinator. If a denied, unapproved or reused call has an effect, evidence verification accepts unexpected trust, or access might have escaped scope, stop the exercise. Preserve the minimum evidence locally and contact the named security escalation owner. Keep the working copy untouched until the owner has decided how to reconcile unknown side effects. The coordinator acknowledges privately, records scope and severity, assigns remediation, and directs any retest or pause. The owner handles access suspension and resolves closure. [Security policy](../../../SECURITY.md) · [Disclosure proposal](../review/maintenance-disclosure.md)
