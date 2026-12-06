# ADR-0002 Local-first operation and SQLite persistence

**Status** Accepted

## Context

Session authority must survive restart and coordinate concurrent consumption while supporting local operation.

## Decision

Use SQLite for durable local state and avoid a network service dependency. M3 uses bundled SQLite with WAL, `synchronous=FULL`, schema integrity checks and an exclusive sidecar OS lock. See [durable authorization](../../specifications/durable-authorization.md).

## Alternatives

In-memory state loses approvals and limits on restart. A managed database adds administration and a network dependency.

## Consequences

Use bounded write transactions and integration tests for recovery and contention. Local filesystem and backup permissions remain operator responsibilities.
