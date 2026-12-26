# Engineering backlog

| Priority | Task | Dependencies | Status | Acceptance |
| --- | --- | --- | --- | --- |
| P0 | WW-M0-01 Foundation and architecture | None | Complete | Meet the M0 roadmap criteria and record the checkpoint, verification and Git status. |
| P1 | WW-M1-01 Contract compiler and decision engine | WW-M0-01 | Complete | Verify strict compilation, versioned digests, deterministic decisions, in-memory reservations, approval challenges, confidentiality and the offline CLI. |
| P1 | WW-M2-01 MCP stdio mediation | WW-M1-01 | Complete | Demonstrate an actual external tool integration and zero upstream invocations for rejected requests. |
| P1 | WW-M3-01 Durable sessions, budgets and approvals | WW-M2-01 | Complete | Test transaction contention, one-use approval and recovery after restart. |
| P2 | WW-M4-01 Receipts, replay and bounded checks | WW-M3-01 | Complete | Verify anchored evidence, first divergence and counterexample traces independently. |
| P2 | WW-M5-01 Operator control plane and workstation | WW-M4-01 | Complete | Test authenticated status and approval workflows against persisted runtime state. |
| P2 | WW-M6-01 Interoperability and release readiness | WW-M5-01 | Private candidate delivered | Record package/transport compatibility and reproducible defensive validation and benchmark results. Prepare owner release review. |
| P2 | WW-RC-01 Private release assurance | WW-M6-01 | Review and private verification | Use the exact reviewed commit and approved distribution terms. Publication awaits the owner decisions in the [register](docs/release/review/owner-decisions.md). |
| P2 | WW-RC-02 Private preview preparation | WW-RC-01 | Documentation closeout, cohort on hold | Complete the [owner authorization record](docs/release/preview/authorization.md) before allowing any access to the frozen reviewed candidate. |
| P2 | WW-PREVIEW-02 Preview operations and artifact trust | WW-PREVIEW-01 | Engineering accepted, cohort on hold | Retain the exact verified candidate records and the owner HOLD. See the [handoff](docs/engineering/handoffs/WW-PREVIEW-02.md). |
| P2 | WW-PREVIEW-03 Evaluator rehearsal and launch decision | WW-PREVIEW-02 | Engineering verified | Record the owner's decision and preserve the [owner hold](docs/release/preview/launch-decision.md). |
| P1 | WW-M7-01 Durable multi-tool workflow authorization | WW-M6-01 | Engineering complete, cohort on hold | Retain the verified engineering evidence and keep distribution at the owner gate. |
| P1 | WW-M8-01 Trusted multi-server and policy management | WW-M7-01 | Engineering complete, cohort on hold | Preserve the [exact private candidates](docs/release/preview/ww-m8-01-verified.json) and the unchanged authorization gate. |
| P1 | WW-M9-01 Multi-context authority | WW-M8-01 | Engineering complete, cohort on hold | Preserve the [verified private candidates](docs/release/preview/ww-m9-01-verified.json) and the owner HOLD. |
| P1 | WW-M10-01 Streamable HTTP and single-owner deployment | WW-M9-01 | Engineering complete, cohort on hold | Deliver mixed-transport tests, private Windows and Ubuntu packages, and the accepted container. Keep the owner gate closed. |
| P1 | WW-UI-01 Operator workstation redesign | WW-M11-01 | Engineering accepted, owner review pending | Distinct Windows and Ubuntu packages verified. Preserve the frozen artifacts and HOLD. [Handoff](docs/engineering/handoffs/WW-UI-01.md) |
| P1 | WW-OWNER-01 Product operability and owner readiness | WW-UI-01 | Engineering accepted, owner review pending | Review the [handoff](docs/engineering/handoffs/WW-OWNER-01.md), run the local tour and record actionable observations. Preserve HOLD. |
| P1 | WW-M11-01 Operational hardening | WW-M10-01 | Engineering accepted, feature scope frozen | Preserve the [reviewed M11 archives](docs/release/preview/ww-m11-01-verified.json). Record an owner decision before independent evaluation. |

WW-PREVIEW-01 verification and owner-controlled follow-up are tracked in the [preview handoff](docs/engineering/handoffs/WW-PREVIEW-01.md).
