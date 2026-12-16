# Preview exit and decision record

**Purpose** Close an approved cohort with recorded evidence and a decision by the project owner. The coordinator tallies results, verifies cleanup and identifies follow-ups. Retain the completed roster, reports and decision in the approved private system.

## Acceptance criteria

| Area | Passing acceptance |
| --- | --- |
| Delivery and install | Every participant verifies the exact digest and candidate version on their approved platform, installs in an unused directory, and passes the package smoke. Record elapsed time from receiving the archive to a passing smoke, separately from downloads or runtime installation. Flag an unexplained failure or more than 30 minutes of active setup for triage before broadening access. |
| Behavior | Each participant completes the guided allowed, denied and request-bound approval steps. Independent counts are 1 after denial and 2 after approval and after the repeat. Record receipt verification and matching replay. |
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
