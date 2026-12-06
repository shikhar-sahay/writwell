# Live session

| Field | Value |
| --- | --- |
| Milestone | M0 locally verified, M1 authorized |
| Active task | WW-M1-01 Contract compiler and decision engine |
| Updated | 2026-12-06 IST |
| Branch | `main` |
| Authorized scope | Deliver M0, then implement and verify M1. |

## Checkpoint

The managed session verified the existing foundation in the `CS Work/writwell` checkout. Reversible staging and authenticated remote access succeeded through supported escalation. All thirteen local quality commands passed, including the full frozen install. The test suites passed four Rust CLI tests and two frontend tests. See the [M0 handoff](docs/engineering/handoffs/WW-M0-01.md#foundation-delivery-checkpoint) for the preflight and exact verification reference.

## Authorized M1 scope

Introduce `writwell-core` and `writwell-contract` with bounded strict YAML compilation, exact deterministic authorization, canonical SHA-256 digests, in-memory session controls and request-bound approval challenges. Keep pure evaluation independent of atomic reservation and keep approval challenges non-dispatchable. Document the trusted metadata boundary for confidentiality. Extend the CLI and update workstation status. Execute all local gates before recording completion. MCP mediation, durable state, authenticated approval grants, signed receipts, replay and invariant verification sit beyond this scope.
