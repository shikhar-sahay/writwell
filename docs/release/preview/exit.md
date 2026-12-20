# Preview exit and decision record

**Purpose** Close an approved cohort with recorded evidence and a decision by the project owner. The coordinator tallies results, verifies cleanup and identifies follow-ups. Retain the completed roster, reports and decision in the approved private system.

## Acceptance criteria

| Area | Passing acceptance |
| --- | --- |
| Delivery and install | Every participant verifies the exact digest and candidate version on their approved platform, installs in an unused directory, and passes the package smoke. Record elapsed time from receiving the archive to a passing smoke, separately from downloads or runtime installation. Flag an unexplained failure or more than 30 minutes of active setup for triage before broadening access. |
| Behavior | Each participant completes the guided allowed, denied and request-bound approval steps. The count stays at one through denial and approval itself, then rises to two after the exact resubmission and remains there through the reuse attempt. Record receipt verification and matching replay. |
| Safety and reliability | Zero denied, pending or reused calls have an upstream effect. Zero additional invocations come from restart or offline analysis. Any interrupted operation receives a reconciled outcome or documented uncertainty with no automatic retry. No production secrets, shared credentials, or unauthorized sharing. |
| Comprehension and feedback | Every participant explains what is approved, how to check denial, how to treat unknown outcomes, and what a trusted checkpoint and replay establish. Every participant submits one redacted report or completion record. |
| Performance | Record platform and observed first-run or request latency, separating human approval time. Repeated, unexplained synthetic local calls taking longer than two seconds merit investigation when there is no approval wait or deliberate timeout. This is a preview triage threshold. [Benchmarks and limits](../review/benchmark-review.md) |
| Support and closure | Classify every report, record follow-up owners and dates, confirm access was revoked or expired, and record recipient cleanup acknowledgement and retention or deletion disposition. No unresolved security or integrity blocker is acceptable. |

Evaluate destinations process by process and platform by platform. A hosted Ubuntu pass is engineering evidence. A participant’s unaided Ubuntu install counts only if an actual approved participant ran it.

## Decision template

- Candidate, run, platform and digests
- Owner approval reference, coordinator, dates and cohort size
- Per-participant completion by criterion and observed values
- Incidents, open problems, residual risk and accepted exceptions
- Access revocation, cleanup, evidence retention and deletion confirmations
- Owner decision, reason, date and any next acceptance criteria

Choose **close assessed** when the criteria pass, **pause** for unresolved integrity, security, authorization or privacy concerns, or **return to engineering** for reproducible blocking failures. An expanded cohort or other distribution requires its own explicitly authorized scope and verified artifact. An owner signature and recorded evidence or a specific hold disposition complete this record. [Authorization record](authorization.md)

## WW-EVAL-01 scorecard

Record **met**, **assisted**, **not met**, or **unobserved** plus a short observation for each row. Leave results blank until a reviewer actually evaluates the candidate. Have each reviewer work independently first and record prompts or coordinator intervention.

| Area | Evidence for success | Result or observation |
| --- | --- | --- |
| Installation | Exact candidate, independently checked digest, applicable prerequisites, isolated launch and confirmed cleanup | |
| Functionality | Allowed and denied effects, exact resubmission and single-use approval, persistent accounting and anchored evidence | |
| Usability | Reviewer explains Writwell's purpose, navigates the workstation, uses the action and recovery guidance, and adapts the policy unaided | |
| Security | Zero unexpected unauthorized effects, no synthetic secret in the shareable report, and an explanation of checkpoint trust and modeled limits | |
| Practical value | A credible use case, value beyond direct tool access, most useful capability and largest adoption barrier | |

Treat a missing independent result as missing evidence. Record a provider or documentation fix only when a concrete observation supports it. Classify findings as release-blocking security, correctness or installation defects, material reliability or usability problems, documentation defects, documented limitations, deferred feature requests or owner decisions. Resolve or explicitly disposition blockers before recommending release. Recheck only the affected acceptance when appropriate. [Publication checklist](../review/release-checklist.md)

## Coordinator-only answer key

Keep this section out of the reviewer handoff until after they submit their observations. For the independent comparison, move the approval requirement from `approval.txt` to `allowed.txt` and explicitly deny `interrupt.txt` with its exact existing selector. Keep the existing permissions, budget and flow rules. Check the first evaluated request for each resource. Expect `allow` for `approval.txt`, `approval_required` for `allowed.txt`, and the `explicit_deny` reason for `interrupt.txt`. Accept equivalent valid policies with the same authority. Check that the original recorded execution results and independent effect count stay unchanged. Score the reviewer's reasoning and any assistance separately.
