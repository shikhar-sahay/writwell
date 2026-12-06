# ADR-0001 Rust workspace and modular architecture

**Status** Accepted

## Context

Writwell needs one build graph and clear boundaries between deterministic decisions, I/O and presentation.

## Decision

Use Rust and a Cargo workspace. Start with one CLI crate. Introduce domain, runtime and persistence crates when they have actual callers.

## Alternatives

A monolith minimizes initial package work but makes architectural boundaries less visible. A service-per-component design adds deployment and trust boundaries before use.

## Consequences

Rust and platform linkers are developer prerequisites. Keep the planned dependency direction in the architecture overview.
