# ADR-0004 MCP stdio-first integration

**Status** Accepted and verified for the M2 tools subset.

## Context

The first useful implementation should mediate one real MCP setup without network infrastructure.

## Decision

Begin with stdio on both legs and target MCP 2026-07-28. The [M2 integration specification](../../specifications/mcp-integration.md) records the exact external client and server pairing.

## Alternatives

Streamable HTTP expands transport, authorization and deployment scope. Legacy handshake support would add a second lifecycle.

## Consequences

Keep logs on stderr and terminate each leg explicitly. Record actual external versions and results before compatibility claims.
