# Live session

| Field | Value |
| --- | --- |
| Milestone | M4 complete |
| Last task | WW-M4-01 Evidence & Verification |
| Updated | 2026-12-08 IST |
| Branch | `main` |

## Verified baseline

The assignment checkout and private origin matched clean M3 tip `3f19084a323bb1d7ba7f5d8f6fed22a7c9c8fd38`. A reversible temporary ref verified Git writes under supported escalation. Rust and Cargo 1.100.1, native MSVC, Node 22.17.0 and pnpm 10.12.4 were available. All 13 local gates passed with 55 Rust tests and two frontend tests. The Node 24.23.0 suite passed 22 real MCP subprocess tests. The upstream counter stayed at one after denial, durable budget remained 1/2 across restart, exact approved execution dispatched once, and recovery did not repeat any sends. All six jobs on the exact M3 tip passed. [M3 handoff](docs/engineering/handoffs/WW-M3-01.md) · [M3 CI](https://github.com/shikhar-sahay/writwell/actions/runs/47696923021)

## Completed implementation

1. Establish a typed, versioned, bounded evidence format with deterministic domain-separated SHA-256 and strict Ed25519 verification. Keep verifier trust explicit and retain independent checkpoints separately from bundles.
2. Attach signing and persistence to the same SQLite transactions as state mutations and startup recovery. Use an explicit M3 upgrade boundary. Keep the local owner lock, private-directory protection and dispatch permit ordering.
3. Capture minimal evidence by default. Optional replay captures derived policy inputs and signed pre-request state, never full arguments or upstream results. Replay and bounded exploration use the contract evaluator and have no transport dependency.
4. Explore a strict finite model with deterministic BFS, bounded resources and reproducible counterexamples. Test working policy as well as genuine policy mistakes.
5. Run integrated demonstrations, review the security boundaries, verify all quality gates, push and close the handoff after hosted verification.

## Recovery and acceptance matrix

Recovered on 2026-12-08 IST. Local `main` at `1c9a1ac` was four commits ahead of private `origin/main` at the verified M3 tip. The index was empty. Unstaged hardening and workstation/documentation edits were intact. The interrupted automatic approval review had reached its usage limit before running the final commit command. No M4 handoff or generated counterexample was present in the checkout.

| Area | Recovered status | Work remaining |
| --- | --- | --- |
| Evidence primitives, key trust, chain and checkpoints | Implemented and verified in focused tests | Recheck after input-bound hardening and run all gates. |
| Durable evidence, migration, approval and recovery | Implemented and verified in focused tests | Review signed-state reconciliation and rerun real failure and restart cases. |
| Baseline and counterfactual replay | Implemented and verified in the integrated demonstration | Review recorded duplicate and conflict handling, then repeat the real trace. |
| Bounded exploration | Implemented and verified in the integrated demonstration | Recheck atomic modeled recovery and capture final exploration counts. |
| Static workstation and current documentation | Partially implemented | Format, add command reference and handoff, and validate links and tests. |
| Final delivery | Missing at recovery | Full gates passed, the implementation was pushed and all six hosted jobs passed on the implementation revision. |
| Signing-key rotation | Optional and intentionally deferred | Confirm explicit rejection and document the separate-chain transition. |
| Current blockers | None on recovery | Supported escalation again verified Git and private-origin access. |

## Evidence implementation checkpoint

Canonical commitments and the Ed25519 chain passed independent SHA-256 and RFC 8032 vectors. Storage now appends within the authorization, approval, attempt, outcome and recovery transactions. The activation receipt labels M3 history as unsigned. Replay capture remains opt-in at initialization or migration.

## Integrated verification checkpoint

The real gateway workflow produced 20 signed receipts, including three observed successes, a consumed operator approval, an explicit denial and one recovered-unknown execution. Independent Node Ed25519 verification confirmed a production signature. An anchored prefix ending early produced the incomplete-coverage status. Baseline replay matched seven evaluations. The stricter comparison diverged at receipt 3, and the finite model produced a reproducible two-step counterexample with no analysis-induced upstream call. The separate live SQLite fault test blocked dispatch when inserting evidence failed.

## Final local acceptance

All Rust, frontend and documentation gates passed along with the pinned full MCP suite, with 68 Rust tests, 24 subprocess tests and two frontend tests. The final integrated case verified 20 receipts, matched all seven baseline decisions, diverged at receipt 3 and reproduced the shortest two-step counterexample. The safe model expanded 3,771 states and attempted 26,128 transitions. The independent upstream counter remained four. The tracked synthetic example and the explicit unsupported key-rotation command were also verified. All six hosted jobs passed on implementation commit `88051990da09c27a93ff159f732b8a04e1ca1f74`. The run covered Rust on Windows and Linux, real MCP interoperability on Windows and Linux, Workstation, and Documentation. [M4 implementation CI](https://github.com/shikhar-sahay/writwell/actions/runs/47896143957) [M4 handoff](docs/engineering/handoffs/WW-M4-01.md)

## Evidence trust baseline

A trusted key authenticates gateway assertions. It cannot prove that a gateway correctly observed the external system. Local state, a valid prefix and an embedded checkpoint cannot prove independent completeness. A separately retained checkpoint establishes coverage through its own sequence. A compromised key or gateway, host containment and exactly-once upstream behavior remain outside the evidence guarantees.

## Next task

WW-M5-01 is the next recommended assignment, subject to authorization. Begin with authenticated operator workflows backed by real persisted status, approvals, and evidence lookup. Use the [M4 handoff](docs/engineering/handoffs/WW-M4-01.md) and verify the clean starting revision and hosted run before implementation.
