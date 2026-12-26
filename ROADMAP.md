# Roadmap

| Milestone | Status | Exit criteria |
| --- | --- | --- |
| M0 Foundation and architecture | Complete | Canonical specs, threat model, ADRs and handoff exist. CLI and workstation build with locked dependencies and smoke tests. Quality gates are configured, verification gaps and push status recorded. |
| M1 Contract compiler and deterministic authorization | Complete | Compile the supported AEC subset, produce canonical digests and deterministic default-deny decisions, and verify session, confidentiality and approval challenge semantics through the library and CLI. |
| M2 Real MCP gateway | Complete | A pinned external client and server complete a supported stdio tool call. A counting fixture proves denied and malformed requests do not dispatch. Transport limits and unrecognized operations are tested. |
| M3 Durable authorization, approvals and recovery | Complete | SQLite preserves contract/session associations, budgets and one-use approvals across restart. Concurrent and crash-window tests validate reservation and recovery behavior. |
| M4 Evidence, replay and invariant verification | Complete | An independent verifier detects altered anchored evidence. Replay reports a known first divergence, and bounded exploration emits a reproducible counterexample and bounds. |
| M5 Operator workstation | Complete | An authenticated local control plane supports real session inspection, approval and evidence lookup in the UI. Browser tests cover accessible core workflows. |
| M6 Interoperability, adversarial testing, benchmarks and release preparation | Private candidate delivered | Record exact external versions, verify defensive boundary regression cases, publish reproducible benchmark methodology and prepare a release review for the owner. |
| M7 Durable multi-tool workflow authorization | Complete, private engineering only | Verify durable lifecycle and cross-tool clearance, evidence and replay, browser and package acceptance on Windows and Ubuntu. |
| M8 Trusted configuration and policy lifecycle | Complete, private engineering only | Verify immutable bindings, signed management, safe rollback, real three-server acceptance and exact private Windows and Ubuntu artifacts. |
| M9 Multi-context authorization and scoped revocation | Complete, private engineering only | Verify shared accounting, scope and identity on both private engineering packages and preserve the owner gate. |
| M10 Streamable HTTP and private deployment | Engineering complete, cohort on hold | Verify mixed-transport authority, signed transport evidence, native packages, a non-root container and the exact private hosted run. |
| M11 Operational hardening and initial release scope | Engineering accepted, feature scope frozen, cohort on HOLD | Verify owner diagnostics, controlled HTTPS maintenance, bounded reliability, fresh packages and authenticated hosted acceptance. |

Milestones require explicit task authorization. Licensing, public distribution and deployment remain owner decisions.

WW-RC-01 reviews the private M6 candidate and prepares owner publication decisions outside milestone development. [Review dossier](docs/release/review/README.md)

WW-PREVIEW-01 adds a [packaged synthetic evaluation workflow](docs/engineering/handoffs/WW-PREVIEW-01.md). It does not open the privately gated cohort or replace the reviewed distribution candidate.

WW-PREVIEW-02 adds [candidate trust and local preview operations](docs/engineering/handoffs/WW-PREVIEW-02.md) with private delivery verified on both supported platforms and the owner gate on hold.

WW-PREVIEW-03 verified the corrected [engineering candidate](docs/engineering/handoffs/WW-PREVIEW-03.md) and prepared the first cohort decision. Distribution remains owner-controlled.

M9 passed [engineering acceptance](SESSION.md#ww-m9-01-acceptance-matrix) on Windows and Ubuntu. Each database still has one exclusive gateway owner.

## Workstation review

[WW-UI-01](docs/engineering/handoffs/WW-UI-01.md) is the owner-authorized frontend presentation and interaction exception to the product freeze. Its historical engineering artifacts are separate from the frozen M11 packages. [WW-OWNER-01](docs/engineering/handoffs/WW-OWNER-01.md) prepares the owner to launch, demonstrate and navigate the same product from source. External evaluation and distribution remain on HOLD.

## Owner technical learning

The [technical mastery programme](docs/learning/README.md) is owner-led study of the frozen product. WT-01 through WT-04 are learning phases. Independent evaluation and distribution remain on HOLD, and stabilization depends on actual evaluation findings.

## Initial release path

M0–M10 established the runtime and deployment surface. M11 is the final planned feature-development milestone. The [initial release scope](docs/release/initial-scope.md) sets the boundaries for independent synthetic technical evaluation and a proposed `v0.1.0`. After engineering acceptance, the owner decides whether to authorize the evaluation and exact candidate. Stabilization addresses concrete security, correctness, reliability, installation, supported compatibility, material usability and documentation findings. Publication requires its own release decision. Deferred features carry no release requirement.
