# Maintenance and disclosure proposal

## Candidate and compatibility policy

Use a development or release-candidate version until the intended public compatibility policy is approved. Identify every archive by version, commit, architecture and digest. Define active versions and a support window before public release. Candidate CI currently exercises Windows x86_64 and Ubuntu 24.04 x86_64. Test security patches on both targets and retain exact private artifacts through the review window.

Track configuration, SQLite schema, evidence, replay, finite scenarios, operator API and MCP wire compatibility individually. Publish each breaking change and a migration or coexistence plan. Back up the protected state, related signing identity and SQLite companion files safely offline. Retain trusted public keys and checkpoints independently. Rehearse restoration before upgrading an operational session, and account for already possible side effects and externally anchored history. Review advisories before each candidate and regularly during an approved support window.

## Private vulnerability reporting draft

Until the owner designates a channel, use the existing [Security policy](../../../SECURITY.md) to arrange an approved private route. For a future eligible public repository, the owner can consider GitHub private vulnerability reporting and name a responder. A report should include the affected version, supported configuration, observed versus expected behavior, and a minimal safe description with confidential material removed. Response targets and supported versions are pending owner approval. [GitHub private reporting setup](https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/configure-vulnerability-reporting/configure-for-a-repository)

1. Acknowledge privately via the selected channel and restrict access to the report.
2. Establish version, scope, severity and affected boundary. Preserve relevant evidence and avoid sending private state or credentials.
3. Decide containment, remediation, supported patch versions and a coordinated disclosure date with the owner and reporter.
4. Validate regression, package integrity and exact-commit CI. Investigate possible effects independently before retrying uncertain requests.
5. Obtain publication approval for any advisory or patch. Record decisions and follow-up actions privately.
