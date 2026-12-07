# Engineering backlog

| Priority | Task | Dependencies | Status | Acceptance |
| --- | --- | --- | --- | --- |
| P0 | WW-M0-01 Foundation and architecture | None | Complete | Meet the M0 roadmap criteria and record the checkpoint, verification and Git status. |
| P1 | WW-M1-01 Contract compiler and decision engine | WW-M0-01 | Complete | Verify strict compilation, versioned digests, deterministic decisions, in-memory reservations, approval challenges, confidentiality and the offline CLI. |
| P1 | WW-M2-01 MCP stdio mediation | WW-M1-01 | Complete | Demonstrate an actual external tool integration and zero upstream invocations for rejected requests. |
| P1 | WW-M3-01 Durable sessions, budgets and approvals | WW-M2-01 | Complete | Test transaction contention, one-use approval and recovery after restart. |
| P2 | WW-M4-01 Receipts, replay and bounded checks | WW-M3-01 | Local gates passed, hosted CI pending | Verify anchored evidence, first divergence and counterexample traces independently. |
| P2 | WW-M5-01 Operator control plane and workstation | WW-M4-01 | Planned | Test authenticated status and approval workflows against persisted runtime state. |
| P2 | WW-M6-01 Interoperability and release readiness | WW-M5-01 | Planned | Record package/transport compatibility and reproducible defensive validation and benchmark results. Prepare owner release review. |
