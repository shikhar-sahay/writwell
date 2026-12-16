# Scope and authorization record

**Purpose** Record the owner’s approval before any named recipient gets access. The release coordinator completes and verifies this record in the approved private system. Keep recipient identities and acknowledgements outside Git.

## Default proposed scope

One or two named evaluators, one bounded session per evaluator on an approved x86-64 Windows or Ubuntu 24.04 host. The initial cohort uses only the packaged synthetic fixture, the documented local browser, and a compatible local MCP client that the coordinator has verified. The artifact stays on the designated machine or account. Recipients may run the guide and report findings privately. Public posting, onward sharing, source access, remote service exposure, production integrations, and live or personal data are outside this scope. Provide no shared credentials or developer checkout access.

Before enrolling anyone, record their verified identity and contact, platform, ability to isolate the host, compatible MCP client and version, evaluation purpose, and acknowledgement of the scope, handling terms and dates. Grant individual access through the approved named channel. An expiry or access revocation cannot remove a copy already downloaded, so require each participant to acknowledge their cleanup responsibility.

## Owner approval fields

Keep the filled version private. A blank field or unchecked release prerequisite means hold.

- [ ] Owner name, dated written decision and private approval reference
- [ ] Coordinator and backup, private support channel, private security escalation channel and staffed hours
- [ ] Approved recipient roster, per-recipient scope, machine and client, and acknowledgement records
- [ ] Start and stop dates, access review and revocation date, and data retention and deletion dates
- [ ] Candidate `40cd623695e8f3a7c3bb2cbad84549a7134fa4a9`, run `49557027452`, platform-specific artifact IDs and exact inner digests from the [installation guide](install.md)
- [ ] Authorized private delivery mechanism and separate trusted digest confirmation. Record whether the owner accepts the signed provenance gap for this scope
- [ ] Permission to redistribute the exact binaries and recipient materials. Record the applicable project terms and contributor rights, upstream attribution, bundled notices, and permitted name use. Capture the approval reference and any restrictions
- [ ] Approval to share with these recipients only and authority to pause or revoke access
- [ ] Decision recorded as **GO** or **HOLD**. A change to recipients, terms, scope, digest, or delivery channel requires a new decision

The project owner is accountable for the decision and legal questions. The release coordinator administers access and checks the final acknowledgements. This record is complete when every prerequisite has supporting evidence and the owner has recorded an explicit decision. No decision is implied by successful CI. [Owner decision register](../review/owner-decisions.md)
