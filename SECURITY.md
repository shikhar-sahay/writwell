# Security

See the [defensive evaluation](docs/security/adversarial-evaluation.md), [claims matrix](docs/security/claims.md) and [dependency audit](docs/security/dependency-audit.md) for the internal candidate review.

Writwell mediates a restricted modern MCP tools surface over stdio and authenticated loopback Streamable HTTP. [Transport security](docs/specifications/streamable-http.md) defines endpoint admission, TLS, credentials and interruption boundaries. The gateway derives exact policy inputs from trusted pinned bindings and commits durable authorization and execution intent before forwarding. Approval is authenticated through a separate local operator channel. Authorization and execution transactions commit signed records alongside runtime state. A separately trusted key authenticates receipt provenance, and an independently retained checkpoint establishes coverage through its sequence. The loopback browser workstation uses an independent browser session and delegates privileged actions to the existing gateway owner. [Workstation security](docs/security/workstation.md) describes its browser and host trust assumptions. Direct tool access, upstream side effects, host confinement and unmodeled information flow are outside that boundary. See the [threat model](docs/security/threat-model.md).

The owner has yet to designate a confidential reporting channel or disclosure timeline. If you encounter a security issue, request a private reporting route from the repository owner before sharing sensitive details. Include the affected revision, deployment context, impact and a minimal description. Keep credentials and private data out of reports and project history. See the [draft reporting and maintenance proposal](docs/release/review/maintenance-disclosure.md) for the decisions required before public distribution.

The [workflow model](docs/specifications/workflow-security-model.md) binds confidentiality to the configured session. [Opt-in multi-context mode](docs/specifications/multi-context-authority.md) adds scoped principal authority and owner-wide accounting and transfer checks. The [private preview](docs/release/preview/authorization.md) remains on HOLD.

## Managed configuration

Trusted local configuration and the authenticated operator define admitted server identity. A healthy process has no authority from discovery alone. The durable attempt requires the pinned bindings and current administrative gate. Workstation management can validate an observed admitted revision and inspect policy, snapshot and lifecycle state. Only the trusted local configuration and CLI select executable settings. The [managed configuration specification](docs/specifications/managed-configuration.md) describes process replacement, availability and recovery boundaries.

## Multi-context authority

The opt-in [multi-context authority](docs/specifications/multi-context-authority.md)
requires an independently provisioned capability for each governed session.
Scoped operator sign-in follows separate credentials and current durable roles.
Shared limits and clearance apply only to operations mediated by this owner.
Executable and declared script digests are checked at launch. Trusted host
paths and undeclared dependencies remain deployment assumptions.
