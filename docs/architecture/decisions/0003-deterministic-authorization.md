# ADR-0003 Deterministic authorization and fail-closed semantics

**Status** Accepted

## Context

Agent output and upstream data can be influenced by untrusted content.

## Decision

Evaluate typed policy independently of model judgment. Unknown, invalid and unsupported security-sensitive paths fail before dispatch.

## Alternatives

Model-based judgment is nondeterministic. Default-allow behavior makes gaps account for authority.

## Consequences

Operator contracts must enumerate allowed boundaries. Unsupported inputs must produce diagnosable outcomes.
