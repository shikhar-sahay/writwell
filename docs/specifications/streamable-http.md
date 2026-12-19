# Streamable HTTP and deployment

**Status:** WW-M10-01 design. Implementation and verification are tracked in the [acceptance matrix](../../SESSION.md#ww-m10-01-acceptance-matrix).

## Wire protocol

Support the MCP 2026-07-28 tools subset on stdio and Streamable HTTP. HTTP requests use POST with one strict JSON-RPC message, explicit version metadata and matching routing headers. HTTP ingress responds with JSON. HTTP upstreams may answer with JSON or bounded request-scoped SSE. The revision removes the protocol session and initialization handshake. Authenticate every governed HTTP operation and reject legacy session headers. The durable Writwell session, workflow, credential, socket and operator login have separate lifetimes.

GET notification streams, stream resumption, legacy protocol fallback, notifications over HTTP, server-driven input requests, arbitrary resources and prompts, and browser use of the MCP listener are outside the supported surface. Connection cancellation supplies no evidence that a remote side effect stopped.

## Authority and endpoint admission

Reuse the existing gateway authorization, SQLite owner, storage transaction, signed outcome and single-consumption permit. Discovery retrieves candidates and never invokes tools. Only trusted host configuration selects an endpoint and explicit destination address. HTTP cleartext is limited to explicitly enabled numeric loopback fixtures. HTTPS validates endpoint identity and the configured trust store using standard TLS. Disable redirects, automatic proxies and governed request retries. HTTP bindings must declare a transfer destination so existing clearance checks apply to remote operations.

Keep an upstream credential separate from context and operator authentication. Bind the reference and its revision to the trusted configuration snapshot. Protect the credential with the same trusted host-account and directory boundary as private runtime material. Never forward inbound credentials. A remote revision binds an admitted endpoint, address, trust configuration and pinned tool schemas. It supplies no statement about the digest of the remote executable.

## Persistence and interruption

Preserve legacy stdio revision serialization and receipt bytes. Use additive, versioned transport commitments through the existing managed registry and evidence path. Before issuing a permit, recheck the bound generation and durable current authority. Retire an invalid generation and require discovery and schema verification under a new generation before further use. A transport failure after the attempt commits leaves a conservative outcome with its charge retained. Restart never resends that operation.

## Deployment

Keep the MCP HTTP listener separate from the authenticated operator interface. Start listening only after storage ownership, signing identity, configuration and recovery checks. Managed upstream readiness remains a per-server observation. A supported container will use a non-root single owner with a writable local state volume and read-only application files. Keep the database, WAL, signing identity and ownership lock together. Multi-replica ownership, shared or network volumes, public deployment and production transport setup are outside this milestone.

## Acceptance

Exercise native stdio and HTTP combinations with independently maintained clients and servers, external effect counters and an independent offline verifier. Verify populated M9 state and historical evidence after M10 startup. Review transport-aware replay and finite verification, operator presentation, Windows and Ubuntu extracted packages, and a local single-owner container. Record observed limits, reliability and release artifacts before declaring acceptance.

[Official MCP Streamable HTTP specification](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports) · [Versioning](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning)
