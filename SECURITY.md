# Security

Writwell M1 compiles bounded contracts and makes deterministic policy decisions over normalized metadata. The in-memory session library controls reservations and produces non-authorizing approval challenges. MCP mediation and upstream binding validation are planned for M2. Direct tool access, upstream side effects, host confinement and unmodeled information flow are outside that boundary. See the [threat model](docs/security/threat-model.md).

The owner has yet to designate a confidential reporting channel or disclosure timeline. If you encounter a security issue, request a private reporting route from the repository owner before sharing sensitive details. Include the affected revision, deployment context, impact and a minimal description. Keep credentials and private data out of reports and project history.
