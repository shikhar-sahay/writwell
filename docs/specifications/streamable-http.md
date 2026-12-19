# Streamable HTTP and deployment

M10 implements a bounded MCP 2026-07-28 tools surface across stdio and Streamable HTTP and uses one [durable authority](durable-authorization.md). See the [live acceptance matrix](../../SESSION.md#ww-m10-01-acceptance-matrix) for delivery status.

## Wire protocol

The HTTP endpoint is `POST /mcp`. Each request carries one JSON-RPC message, the version in `params._meta` and `MCP-Protocol-Version`, and matching `Mcp-Method` and, for tool calls, `Mcp-Name` headers. Clients send `Content-Type: application/json` and accept JSON and SSE. Writwell serves discovery, listing and calls with JSON. For upstream requests it handles JSON and a bounded request-scoped SSE exchange with a correlated final response.

The supported revision is sessionless. Writwell rejects legacy session and resumption headers and performs no initialization handshake. The durable authorization session and workflow come from the authenticated context credential. The operator session uses its own local authentication and authorization path. Core capabilities served here exclude prompts, resources, MRTR, transport-managed notifications, GET streams, resumed streams and header-mapped tool arguments. HTTP connection loss is a local cancellation or interruption signal and does not prove the remote effect stopped.

## Ingress

Set `mcp_http` to a dedicated `127.0.0.1:<port>` address in a managed multi-context setup. A port of zero is permitted for a synthetic or client-managed launch and the actual address is written to stderr. `writwell gateway serve-http --config gateway.json` serves only HTTP. The existing `gateway serve` also serves HTTP when that setting is present and keeps stdio active. Leaving the setting absent preserves the stdio-only deployment.

Every MCP POST requires the existing context capability as `Authorization: Bearer <hex>`. The HTTP adapter accepts no credential embedded in JSON. It validates exact Host for the actual listener and rejects requests with Origin because MCP HTTP is intended for local non-browser clients. Every governed call still passes the effective snapshot, lifecycle and server checks in the durable reservation and attempt. Only one governed operation holds the gateway at a time. An overlapping operation may receive HTTP 503 or a stdio gateway-busy response and has no reservation from that rejected request.

`GET /healthz` gives a minimal readiness signal on the same listener after owner initialization. A verified catalog is per-server and time-bound. The public readiness endpoint performs no governed calls. Use `writwell gateway health --config gateway.json` with a fixed port.

## Trusted upstream admission

A remote server entry uses `transport: "streamable_http"`, a canonical `endpoint`, and its explicit IP `address`. HTTP is limited to an IP-literal loopback fixture with `allow_loopback_cleartext: true` and no credential. For HTTPS the configured hostname resolves to the admitted address, without automatic DNS lookup for it. A literal URL address must match the admission address. HTTPS uses maintained rustls certificate validation through platform trust or a configured `tls_ca_pem` trust anchor. Endpoint user information, queries, fragments, redirects and automatic proxies are rejected or disabled. Admission and server identity remain owner-controlled.

HTTPS may use a `credential` object with `environment` and a positive `revision`. Set the referenced `WRITWELL_UPSTREAM_*` variable in the protected gateway process environment. Credential values are loaded for each process launch and kept out of registry and evidence metadata. Local stdio children cannot inherit that prefix through a configured environment allowlist. Rotate equivalent short-lived values under an existing account with a gateway restart. A different principal, endpoint or trust policy needs a new trusted revision and a compatible provisioned owner profile. Existing bound contexts keep their authority and history. Live replacement of a running owner's trusted profile is unsupported.

HTTP bindings require a named transfer destination in the policy. Context and owner-wide confidentiality checks apply to transfers. The signed revision publishes a commitment to the endpoint and explicit address, TLS trust class, credential-presence indicator and protocol version. The immutable launch commitment binds the full non-secret configuration. TLS authenticates the endpoint's certificate identity. The schema pin describes the tool interface. The host behind a remote endpoint and its executable contents remain trusted assumptions.

## Persistence, interruption and bounds

M10 preserves SQLite schema v5. New transport fields are additive and omitted when encoding legacy stdio records. Enabling an authenticated loopback listener leaves legacy authority and signing identity intact. Server and snapshot pins stay in force. The reply is accepted only after correlation and applicable result validation. HTTP transport loss, an incompatible reply or timeout after attempt commitment preserves its accounting and may leave the result unknown. An unhealthy generation is retired until explicit restart and catalog validation. The generation identifies a validated gateway admission epoch for a sessionless endpoint. It never identifies a remote process or TCP socket. No pooled idle HTTP sessions, automatic governed retries or automatic recovery redispatch are enabled.

The existing configuration allows eight upstreams, 64 aliases, 512–262,144 request bytes, 1,024–1,048,576 response bytes, at most 32 catalog pages and a 50–60,000 ms request timeout. HTTP ingress allows 16 connections, at most 32 headers, a 16 KiB header buffer, and separate three-second header and body deadlines. HTTP egress accepts at most 64 SSE messages within the configured total response limit and request deadline. The sole owner is still responsible for context, receipt and accounting capacity. Shutdown stops the listener, cancels active work conservatively, then closes and reaps owned upstreams with their configured deadlines. An already committed remote attempt can still have an effect.

## Offline analysis and workstation

HTTP ingress is included in scoped evaluation receipts. The immutable revision names the egress transport and its admitted endpoint commitment. Bound generation, context, snapshot, verdict and outcome link through the existing signed chain. Verification checks those records and the independently supplied key and checkpoint. Replay reconstructs the transport metadata from signed state and keeps observed outcomes unchanged under alternative policies. Neither analysis path has transport handles.

The optional `generation_scope` in version 1 context scenarios adds ingress parity, replacement and response-loss steps to the finite context model. `matched` uses the production generation equality guard. `any` is a synthetic relaxation for discovery of a stale-permit counterexample. Time, real connections, SQLite and upstream behavior are outside the model.

The authenticated workstation displays configured transports and recent observations, plus a scoped request's ingress, upstream, generation and snapshot. Transport availability and local-integrity or endpoint-pin status have distinct meanings.

[HTTP deployment and private container procedure](../release/http-deployment.md) · [Official MCP Streamable HTTP specification](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports)
