# Private distribution runbook

**Prospective only. Evaluation access remains on hold.** Use the [launch decision](launch-decision.md) and approved private system to record decisions. No row here authorizes delivery.

1. **Select exact artifacts.** The owner chooses a platform, archive digest, source commit, and trusted recipient scope. Recheck archive availability, verified CI run, wrapper metadata and the inner registry match. Record the source and digest separately from the documentation revision. Any replacement needs a fresh review.
2. **Prepare separate verification inputs.** Via the agreed trusted channel, stage vetted copies of `scripts/candidate_registry.py`, `scripts/candidate_archive.py` and `scripts/preview_package.py` from the reviewed source as the recipient's `trusted/` folder. Put the verified registry snapshot identified in the [launch decision](launch-decision.md) there as `registry.json` and independently confirm the expected commit, platform and archive hash. Confirm the trusted verifier files by agreed reference or authenticated integrity metadata. Bundle no credentials or development state.
3. **Confirm identity and terms.** Confirm each named recipient's identity and approved environment. Record their acceptance of scope, synthetic-only use, the prohibition on onward redistribution, approved name use, retention, cleanup and manual feedback boundaries. Escalate unconfirmed provenance or legal terms to the owner. Keep the roster, consent and terms out of Git.
4. **Open bounded private delivery only after explicit authorization.** The coordinator prepares an identity-checked restricted delivery for the exact inner archive. Deliver the checksum and verifier confirmation through the independently agreed route. Record access grants and expiry. Keep any archive URL private to its approved route and recipient.
5. **Recipient verification and start.** Request confirmation of the exact digest, manifest and package status from the [start guide](evaluator-start.md) before active use. Start the [synthetic session](evaluator-session.md) within the approved window. Confirm scope, support route and data-handling expectations.
6. **Support and feedback.** The coordinator uses the [support playbook](support-playbook.md). Accept only authorized manually reviewed feedback through the approved route. Keep sensitive evidence local unless a specific escalation authorizes a minimal retained copy. Record incidents, triage and retest decisions privately.
7. **Revoke access and close.** Close access on stop, withdrawal, expiration or cohort end. Obtain individual cleanup and evidence retention or deletion confirmation. Record unresolved findings and the owner's decision using the [exit record](exit.md). Treat any expanded cohort as a new authorization.

## Stop and suspend

Stop delivery and new tool submissions on suspected substitution, unverified recipient identity, unauthorized access or data use, secret exposure, unexpected dispatch, approval bypass, unexplained evidence or integrity failure, unsafe cleanup, or an unresolved critical or high-severity security defect. Follow these steps:

1. Revoke or disable delivery access, suspend new evaluation and use the designated security route.
2. Stop affected local runners and record the exact candidate, affected scope, timing, outstanding operations and minimal redacted observations. Preserve needed local evidence under agreed retention. Avoid retrying an unknown effect.
3. The named escalation owner assesses impact and the project owner decides on remediation, disclosure, re-verification or closure. A restart requires resolution of the stop reason and renewed authorization where scope has changed.
4. Revoke the hosted grant and ask the recipient to delete the local package and unauthorized copies or confirm authorized retention. Revocation prevents continued access through the controlled channel. Local deletion requires recipient confirmation.
