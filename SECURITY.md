# Security

Writwell M3 mediates a restricted modern MCP tools surface over local stdio. The gateway derives exact policy inputs from trusted pinned bindings and commits durable authorization and execution intent before forwarding. Approval is authenticated through a separate local operator channel. Direct tool access, upstream side effects, host confinement and unmodeled information flow are outside that boundary. See the [threat model](docs/security/threat-model.md).

The owner has yet to designate a confidential reporting channel or disclosure timeline. If you encounter a security issue, request a private reporting route from the repository owner before sharing sensitive details. Include the affected revision, deployment context, impact and a minimal description. Keep credentials and private data out of reports and project history.
