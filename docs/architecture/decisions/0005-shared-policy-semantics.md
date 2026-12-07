# ADR-0005 Shared policy semantics for enforcement and replay

**Status** Accepted

## Context

An independent implementation of policy semantics can disagree with live decisions.

## Decision

Keep one evaluator with explicit versioned inputs for runtime, replay and bounded exploration. Surrounding integrations provide their own transport and storage.

## Alternatives

A separate simulator is faster to prototype but risks divergent behavior.

M4 replay and bounded exploration call the same compiler, evaluator and accounting calculation as the live gateway. The offline crates have no dispatch interface.

## Consequences

The evaluator must remain isolated from I/O. Replay needs recorded state and explicit treatment of missing or hypothetical inputs.
