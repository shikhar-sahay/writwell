# MCP integration strategy

Status **provisional**, planned for M2. The initial target is MCP revision **2026-07-28** over stdio on both sides. Earlier handshake-era clients and servers are outside the initial target. Compatibility has yet to be demonstrated.

## Protocol and lifecycle

The agent client launches Writwell as a server process. Writwell launches one configured upstream as a client and terminates each protocol leg. The selected revision uses no `initialize` handshake. Implement `server/discover` on the client-facing server and call it first on the upstream stdio leg to confirm modern compatibility. Declare the protocol version and applicable client capabilities in request metadata, and validate the upstream version and advertised tool capability before use. The legacy `2025-11-25` handshake and its initialized notification would require a separate compatibility decision.

Each leg carries UTF-8 JSON-RPC objects, one line per message. Validate shape, size, method and metadata before processing and keep diagnostic logs on stderr. Handle `tools/list` locally using discovered, configured bindings and a consistent catalog snapshot. Resolve each `tools/call` against a bound server ID, tool name and canonical schema fingerprint. Fingerprint schemas using a versioned canonical encoding, and invalidate stale bindings on catalog change. Never treat a matching schema as proof of upstream behavior.

## Correlation and failure

Issue separate upstream IDs and map them to the downstream peer, original request ID and runtime session. Bound the pending map, retire IDs on completion and discard late responses safely. Keep protocol errors and tool results with `isError` distinct, and map internal denials or transport failures to documented errors without leaking credentials or raw process output. Cancellation references the original ID and maps to the outstanding upstream call. A timeout or cancellation after possible send cannot confirm that side effects were reversed. Preserve an unknown execution outcome when required and avoid automatic retransmission.

HTTP transport, resources, prompts, subscriptions, elicitation, sampling, multi-round input, task extensions and passthrough of unknown methods are outside the initial scope. Unsupported operations fail closed. Advertise only implemented capabilities.

## Interoperability acceptance

Use MCP Inspector CLI as the external client and the MCP filesystem reference server against a disposable fixture directory. Record package versions and protocol revision, demonstrate listing and a permitted fixture read, and observe the rejection of a disallowed path. Use an instrumented fixture in addition to the external server to prove blocked invocations never reach an upstream. Repeat malformed request, disconnect and logging separation checks before claiming the target works.

## Sources consulted

- [MCP 2026-07-28 versioning](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning)
- [MCP 2026-07-28 stdio binding](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio)
- [MCP 2026-07-28 tools](https://modelcontextprotocol.io/specification/2026-07-28/server/tools)
- [MCP 2026-07-28 cancellation](https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/cancellation)
- [MCP Inspector](https://github.com/modelcontextprotocol/inspector)
- [MCP filesystem server](https://github.com/modelcontextprotocol/servers/tree/main/src/filesystem)
