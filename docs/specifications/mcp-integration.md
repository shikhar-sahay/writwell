# MCP stdio integration

M2 implements a restricted tools gateway for MCP **2026-07-28** over stdio on both legs. A pinned official TypeScript client, an instrumented SDK server and the independently maintained MCP filesystem server exercise this surface.

## Lifecycle and supported messages

MCP has no connection-level protocol session in this revision. Each request includes a JSON-RPC 2.0 request ID and a `params._meta` object with `io.modelcontextprotocol/protocolVersion` and `io.modelcontextprotocol/clientCapabilities`. Optional client identity is descriptive. Writwell discards client metadata after wire validation and generates fresh upstream metadata.

| Message | Gateway behavior |
| --- | --- |
| `server/discover` | Advertises 2026-07-28 and the tools capability, with gateway identity in result metadata and private cache scope with zero TTL. |
| `tools/list` | Returns the configured, pinned binding catalog in one response. Startup verifies that the complete downstream listing fits. |
| `tools/call` | Validates the arguments, reserves policy authority using the active Writwell session and returns the correlated result. A first valid call can precede discovery. |
| `notifications/cancelled` | A matching active request closes the gateway connection and triggers direct-child cleanup. It receives no notification response. Other notifications receive no response. |

Writwell supports this modern revision without a handshake or automatic fallback. Legacy initialization, the removed `ping` method, subscriptions, prompts, resources, arbitrary extensions and server-initiated requests are outside the surface. Unsupported requests receive method-not-found. The gateway rejects `inputResponses` and `requestState` before authorization. An upstream `input_required` response triggers a bounded error and disables that process. The tool may already have had effects, and there is no automatic continuation or retransmission.

The **Writwell authorization session** is an application-level context set in trusted operator configuration. It owns the contract digest, expiry, revision, budget, reservation ledger and confidentiality state. One gateway process owns one such context. No downstream metadata or transport ID can select or reset it. M3 restores this authorization state from the operator-initialized SQLite database after ownership and identity verification.

## Framing and correlation

Each UTF-8 JSON-RPC message occupies one newline-delimited frame. Carriage return before newline is accepted. Byte caps apply while reading and before writing. JSON rejects duplicate decoded keys at every depth, and additionally bounds decoded depth at 32 and nodes at 32,768. A syntactically malformed frame gets a parse error. An oversized or unterminated frame closes the connection. Protocol stdout is reserved for JSON-RPC, and diagnostics use stderr.

Downstream IDs are bounded strings or integers. Writwell generates a distinct authorization ID and a separate increasing numeric upstream ID per process generation. A single call can run at a time. Overlapping requests with different IDs receive busy, and the gateway closes after a duplicate active ID or more than 16 overlapping frames. Completed transport IDs can be reused. An exact request that has already reserved durable execution remains blocked regardless of a new transport ID. Earlier upstream IDs, unsolicited messages and mismatched responses fail the health or correlation checks. These controls do not imply exactly-once execution or general downstream replay protection.

## Upstream catalog and tool results

Writwell discovers each configured server and follows the opaque `nextCursor` values, including the empty string. Repeated cursors, duplicate names, failed discovery, malformed pages and configured limit violations close startup. Only configured tools with reviewed matching fingerprints and supported schemas are exposed. Startup pins the tool definition to that supervised process generation. Live catalog updates and automatic process replacement are outside M2. A process failure invalidates its generation.

Successful results carry validated text content and optional structured data. The gateway commits the observed execution status before returning the result. If an output schema is configured through the pinned tool definition, successful structured data must exist and validate against it. Tool errors retain the `isError` result form with a generic message. Upstream status metadata and unmodeled content blocks are excluded. Unrecognized results trigger a protocol failure and carry an unknown execution outcome when dispatch may have occurred.

| JSON-RPC code | Meaning |
| --- | --- |
| -32700 | Parse error |
| -32600 | Invalid request or unsupported batch |
| -32601 | Method outside the gateway surface |
| -32602 | Missing or invalid metadata, arguments, binding name, or unsupported continuation input |
| -32603 | Gateway internal request identity failure |
| -32022 | Unsupported protocol revision, with the supported versions |
| -32030 | Policy denied the call |
| -32031 | Approval required, with an opaque `data.challenge` and `data.expires_at` |
| -32032 | Session inactive or state unavailable |
| -32033 | Session budget exhausted |
| -32034 | Upstream unavailable before dispatch |
| -32035 | Outcome unavailable after possible dispatch, with `data.outcome` set to `execution_unknown` |
| -32036 | Gateway busy |

An operator can approve a pending challenge through the [separate authenticated operator protocol](approval-authority.md). The client resubmits the exact call after approval. The gateway derives matching authority from durable state without using client approval metadata or MCP continuations.

See the [gateway configuration](gateway-configuration.md) for limits and fingerprint provisioning, and the [architecture](../architecture/overview.md) for the authorization boundary.

## Interoperability and dependencies

The test workspace pins `@modelcontextprotocol/client` and `@modelcontextprotocol/server` 2.4.0, Zod 4.4.3 and `@modelcontextprotocol/server-filesystem` 2.4.2, with a pnpm lockfile. CI exercises the independent filesystem server under Node 24.23.0. The fixture SDK server uses `serveStdio`, and the client pins the modern revision.

The maintained Rust SDK `rmcp` 3.12.1 supports modern lifecycle. M2 uses a narrow `writwell-mcp` layer because its raw input must reject duplicate JSON keys before normalization and apply gateway-specific framing, visibility, metadata and correlation rules on both legs. Tokio 1.54.1 provides asynchronous pipe I/O, process supervision and deadlines. The gateway uses `jsonschema` 0.64.1 with default features disabled, an always-denying retriever and an explicit keyword subset.

## Sources

The normative revision and schemas were retrieved on 2026-12-07 IST. SDK and release documentation supplement the wire specification.

- [MCP 2026-07-28 base protocol and JSON-RPC](https://modelcontextprotocol.io/specification/2026-07-28/basic)
- [Versioning and compatibility](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning)
- [Stdio framing, cancellation and shutdown](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio)
- [Wire schemas for metadata, discovery, errors and tools](https://modelcontextprotocol.io/specification/2026-07-28/schema)
- [Tool schemas and invocation](https://modelcontextprotocol.io/specification/2026-07-28/server/tools)
- [Pagination](https://modelcontextprotocol.io/specification/2026-07-28/server/utilities/pagination)
- [Cancellation](https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/cancellation)
- [Multi Round-Trip Requests](https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/mrtr)
- [Stdio and local server security guidance](https://modelcontextprotocol.io/docs/2026-07-28/tutorials/security/security_best_practices)
- [Official 2026-07-28 release](https://blog.modelcontextprotocol.io/posts/2026-07-28/)
- [TypeScript SDK modern protocol migration](https://ts.sdk.modelcontextprotocol.io/v2/migration/support-2026-07-28)
- [Specification source repository](https://github.com/modelcontextprotocol/modelcontextprotocol)

M7 [workflow binding](workflow-security-model.md) is selected by trusted startup configuration. It uses the same MCP wire mode and pinned tool catalog across multiple upstreams.
