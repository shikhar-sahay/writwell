# Writwell documentation

## Release candidate

- [Install](release/install.md) from a verified Windows or Linux archive.
- [Packaging and provenance](release/packaging.md) explains identity, checksums and builds.
- [Readiness](release/readiness.md) tracks technical and owner decisions.
- [WW-RC-01 release assurance](release/review/README.md) records review evidence, findings and publication decision support.
- [Candidate registry](release/preview/candidates.md), [local diagnostics](release/preview/diagnostics.md) and [local triage](release/preview/triage.md).
- [Evaluator guide and owner launch decision](release/preview/README.md) for the proposed technical rehearsal.
- [Synthetic preview toolkit](release/preview/toolkit.md) for a verified engineering package.
- [WW-RC-02 private preview](release/preview/README.md) provides the owner gate, recipient materials and observed validation.
- [MCP compatibility](compatibility/mcp-matrix.md) records tested implementations.
- [Benchmark methodology](benchmarks/methodology.md) and [results](benchmarks/results.md) describe measured workloads and limitations.
- [Security claims](security/claims.md), [defensive evaluation](security/adversarial-evaluation.md) and [dependency audit](security/dependency-audit.md) connect controls with observed evidence.

## Getting started

- [Project overview](../README.md) describes current capabilities and quickstart.
- [Workstation guide](workstation.md) covers local startup, operator workflows and the integrated browser demonstration.
- [Contributing](../CONTRIBUTING.md) lists toolchains and quality gates.

## Product specifications

- [Product](specifications/product.md) defines users, workflows and MVP acceptance.
- [Execution contract](specifications/execution-contract.md) defines the implemented M1 grammar, canonical identity, session behavior and decision semantics.
- [Evidence](specifications/evidence.md) defines receipt encoding, signing, checkpoint trust and independent verification.
- [Replay](specifications/replay.md) defines trace capture, baseline checks and counterfactual comparisons.
- [Verification](specifications/verification.md) defines finite scenarios and bounded exploration.
- [CLI reference](specifications/cli.md) lists current commands, input requirements and exit codes.
- [Operator API](specifications/operator-api.md) defines the authenticated loopback routes, bounds and errors. [OpenAPI document](specifications/operator-api.openapi.json)
- [MCP integration](specifications/mcp-integration.md) defines the implemented stdio subset and interoperability tests.
- [Multi-context authority](specifications/multi-context-authority.md) records the M9 authority model and bounds.
- [Managed configuration](specifications/managed-configuration.md) defines registry, activation, administrative restrictions and the three-server demonstration.
- [Gateway configuration](specifications/gateway-configuration.md) defines operator inputs, limits and fingerprint enrollment.
- [Durable authorization](specifications/durable-authorization.md) defines SQLite state, ownership and reservation transactions.
- [Approval authority](specifications/approval-authority.md) defines local credentials and the grant lifecycle.
- [Execution recovery](specifications/execution-recovery.md) defines outcomes and tested crash windows.

## Architecture

- [System overview](architecture/overview.md) covers trust boundaries, dependencies and request handling.

## Security

- [Threat model](security/threat-model.md) records assumptions, mitigations and residual risks.
- [Workstation security](security/workstation.md) covers loopback auth, review authority and residual browser risks.
- [Security policy](../SECURITY.md) describes current scope and reporting expectations.

## Engineering

- [Handbook](../AGENTS.md) governs sessions and engineering work.
- [Live session](../SESSION.md) records the latest checkpoint and next action.
- [Roadmap](../ROADMAP.md), [backlog](../TODO.md) and [changelog](../CHANGELOG.md) track the project at different levels.

## Brand identity

- [Identity](brand/identity.md) specifies palette, typography and provisional marks.
- [Workstation design system](brand/workstation.md) describes component and accessibility conventions.

## Architecture decision records

- [0001 Rust workspace](architecture/decisions/0001-rust-workspace.md)
- [0002 Local-first SQLite](architecture/decisions/0002-local-first-sqlite.md)
- [0003 Deterministic authorization](architecture/decisions/0003-deterministic-authorization.md)
- [0004 MCP stdio](architecture/decisions/0004-mcp-stdio.md)
- [0005 Shared semantics](architecture/decisions/0005-shared-policy-semantics.md)
- [0006 Dark-first workstation](architecture/decisions/0006-dark-first-workstation.md)
- [0007 Transactional evidence](architecture/decisions/0007-transactional-evidence.md)
- [0008 Workstation ownership boundary](architecture/decisions/0008-workstation-owner-boundary.md)
- [0009 Managed configuration ownership](architecture/decisions/0009-managed-configuration-ownership.md)

## Archived handoffs

- [Handoff index](engineering/handoffs/README.md) describes the archive format and lifecycle.
- [WW-M0-01](engineering/handoffs/WW-M0-01.md) records the foundation and its verification.
- [WW-M1-01](engineering/handoffs/WW-M1-01.md) records the compiler, evaluator and delivery verification.
- [WW-M2-01](engineering/handoffs/WW-M2-01.md) records the real gateway and interoperability evidence.
- [WW-M3-01](engineering/handoffs/WW-M3-01.md) records durable authority and process-kill evidence.
- [WW-M4-01](engineering/handoffs/WW-M4-01.md) records signed evidence, replay and bounded verification.
- [WW-M5-01](engineering/handoffs/WW-M5-01.md) records the operator API, connected frontend and real browser acceptance.
- [WW-RC-01](engineering/handoffs/WW-RC-01.md) records the release assurance review and remaining owner decisions.

## Workflow specifications

- [Workflow security model](specifications/workflow-security-model.md)
- [Workflow lifecycle](specifications/workflow-lifecycle.md)
- [Workflow information flow](specifications/workflow-information-flow.md)
- [Workflow evidence](specifications/workflow-evidence.md)
- [Workflow replay](specifications/workflow-replay.md)
- [Workflow verification](specifications/workflow-verification.md)

## M9 engineering evidence

- [M9 handoff](engineering/handoffs/WW-M9-01.md) records the implementation, Windows and Ubuntu acceptance, verified packages and owner hold.
- [M9 benchmark results](benchmarks/results.md#m9-windows-multi-context-authorization) link the raw measurements.
