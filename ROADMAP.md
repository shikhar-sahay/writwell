# Roadmap

| Milestone | Status | Exit criteria |
| --- | --- | --- |
| M0 Foundation and architecture | Complete locally | Canonical specs, threat model, ADRs and handoff exist. CLI and workstation build with locked dependencies and smoke tests. Quality gates are configured, verification gaps and push status recorded. |
| M1 Contract compiler and deterministic authorization | Authorized | Strictly compile the supported AEC subset into a deterministic representation. Golden tests cover invalid input, deny precedence, missing permissions and repeatable decisions. |
| M2 Functional MCP runtime | Planned | A pinned external client and server complete a supported stdio tool call. A counting fixture proves denied and malformed requests do not dispatch. Transport limits and unrecognized operations are tested. |
| M3 Stateful security controls and approvals | Planned | SQLite preserves contract/session associations, budgets and one-use approvals across restart. Concurrent and crash-window tests validate reservation and recovery behavior. |
| M4 Evidence, replay and invariant verification | Planned | An independent verifier detects altered anchored evidence. Replay reports a known first divergence, and bounded exploration emits a reproducible counterexample and bounds. |
| M5 Operator workstation | Planned | An authenticated local control plane supports real session inspection, approval and evidence lookup in the UI. Browser tests cover accessible core workflows. |
| M6 Interoperability, adversarial testing, benchmarks and release preparation | Planned | Record exact external versions, verify defensive boundary regression cases, publish reproducible benchmark methodology and prepare a release review for the owner. |

Milestones require explicit task authorization. Licensing, public distribution and deployment remain owner decisions.
