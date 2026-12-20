# Owner decision for the private preview

The [WW-EVAL-01 owner decision package](m11-evaluation-decision.md) identifies the proposed frozen M11 engineering candidate and its verification evidence. The [WW-PREVIEW-03 decision package](launch-decision.md) remains a historical proposal. The frozen WW-RC-02 reference below identifies the earlier review. Use this form to record the selected per-platform archive digests and all separate authorizations.

**Current decision is HOLD.** External access and feedback collection require the owner’s explicit authorization. Complete a copy of this form in the approved private system. Keep names, contact details and acknowledgements out of Git.

The proposed scope is one or two named evaluators using the bundled synthetic fixture, the packaged MCP client and a trusted local browser. The historic frozen WW-RC-02 binary source is `40cd623695e8f3a7c3bb2cbad84549a7134fa4a9` from run `49557027452`. The current engineering recommendation has its own verified source and checksums in the [M11 evaluation decision](m11-evaluation-decision.md). Verify the exact selected platform archive and independent inner SHA-256 immediately before an approved handoff. A replacement binary requires a fresh verification cycle.

Use the [candidate registry](candidates.md) to record and independently verify the exact platform digest selected for an owner decision. Engineering verification and CI records do not fill in this form.

| Decision | Default | Owner entry |
| --- | --- | --- |
| Named evaluators | **Not authorized** | Names or private roster reference, platform per evaluator and scope acknowledgement |
| Authorized operating systems | **Not authorized** | Windows x86-64 and/or Ubuntu 24.04 x86-64, matched to each evaluator |
| Owner permission to deliver the exact binaries | **Not authorized** | Redistribution clearance, applicable terms and attribution or notice requirements |
| Recipient onward redistribution | **Not authorized** | Prohibited, or explicitly permitted under specified terms and scope |
| Use of the Writwell name in this private evaluation | **Not authorized** | Permission and any limits on the use of the name |
| Private delivery channel | **Not authorized** | Named access mechanism and who grants or revokes access |
| Independent checksum-verification channel | **Not authorized** | Trusted channel for confirming the expected SHA-256 separately from the archive |
| Acceptance of the signed-build provenance limitation | **Not authorized** | Explicitly accept the lack of verified signed provenance for this scope, or hold |
| Support and security contacts | **Not authorized** | Named contacts, approved private reporting channels and escalation owner |
| Evaluation window | **Not authorized** | Start, end and access revocation dates |
| Artifact retention and deletion | **Not authorized** | Retention and deletion dates for archives and permitted evidence, plus cleanup acknowledgement |
| Evaluation data restrictions | **Not authorized** | Confirm the bundled synthetic fixture only. Exclude production or personal data, credentials, and external tools or accounts |
| Collection of redacted feedback | **Not authorized** | Explicit consent, permitted fields, private collection channel and retention period |

**Owner decision record** Enter GO or HOLD, owner approval reference and date, and the scope of the decision. Blank entries retain their defaults. An explicit prohibition on onward redistribution can be recorded as a completed restriction. The coordinator checks each recorded decision before granting any access. The approved distribution scope binds recipients, platforms, terms, digests, and channels. [Owner register](../review/owner-decisions.md) · [Feedback form](feedback.md) · [Exit record](exit.md)
