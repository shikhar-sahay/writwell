# Writwell documentation

Start with the [project overview and quick start](../README.md#quick-start). Writwell governs tool calls routed through its local MCP gateway, with an authenticated workstation for live operator actions and offline tools for evidence analysis.

## Getting started

- [Start the source launcher](workstation.md#local-source-launcher) and [run the synthetic gateway demonstration](workstation.md#guided-documents-demonstration) from a trusted checkout.
- [Start the local workstation](workstation.md#launch) with a configured gateway.
- [Install a verified private candidate](release/install.md) on Windows x86-64 or Ubuntu 24.04 x86-64. [M11 package records](release/preview/ww-m11-01-verified.json)

## Owner learning

- [Technical mastery programme](learning/README.md), [repository reading map](learning/repository-map.md) and [WT-01 sessions](learning/WT-01.md) for personal study of the frozen implementation.

## Architecture

- [System architecture](architecture/overview.md) explains the dispatch path, SQLite ownership, and live and offline interfaces.
- [Product specification](specifications/product.md) describes the intended users and workflows.

### Architecture decision records

- [0001 Rust workspace](architecture/decisions/0001-rust-workspace.md)
- [0002 Local-first SQLite](architecture/decisions/0002-local-first-sqlite.md)
- [0003 Deterministic authorization](architecture/decisions/0003-deterministic-authorization.md)
- [0004 MCP stdio](architecture/decisions/0004-mcp-stdio.md)
- [0005 Shared semantics](architecture/decisions/0005-shared-policy-semantics.md)
- [0006 Dark-first workstation](architecture/decisions/0006-dark-first-workstation.md)
- [0007 Transactional evidence](architecture/decisions/0007-transactional-evidence.md)
- [0008 Workstation ownership boundary](architecture/decisions/0008-workstation-owner-boundary.md)
- [0009 Managed configuration ownership](architecture/decisions/0009-managed-configuration-ownership.md)

## Product specifications

### Policies and workflows

- [Execution contracts](specifications/execution-contract.md) define exact rules, approval requirements, and session limits.
- [Workflow security model](specifications/workflow-security-model.md), [lifecycle](specifications/workflow-lifecycle.md), and [information flow](specifications/workflow-information-flow.md) explain workflow authority and confidentiality.
- [Multi-context authority](specifications/multi-context-authority.md) covers budgets, scoped principals, and revocation under one SQLite owner.

## Operators and administration

- [Streamable HTTP and deployment](specifications/streamable-http.md) defines the supported transport boundaries. [Native and container deployment](release/http-deployment.md) describes the synthetic setup.

- [Gateway configuration](specifications/gateway-configuration.md) covers initialization, tool bindings, and launch pins. [Managed configuration](specifications/managed-configuration.md) covers server and policy revisions, snapshots, and activation.
- [Durable authorization](specifications/durable-authorization.md), [approval authority](specifications/approval-authority.md), and [execution recovery](specifications/execution-recovery.md) describe what commits and what survives restart.
- [Workstation workflows](workstation.md#workflows), [CLI reference](specifications/cli.md), and [Operator API](specifications/operator-api.md) describe the operator interfaces. [OpenAPI schema](specifications/operator-api.openapi.json)

## Security

- [Threat model](security/threat-model.md), [supported claims](security/claims.md), and [workstation security](security/workstation.md) describe the deployment boundary.
- [Defensive evaluation](security/adversarial-evaluation.md) and [dependency audit](security/dependency-audit.md) record engineering evidence. The [security policy](../SECURITY.md) explains reporting.

## Evidence, replay, and verification

- [Signed evidence](specifications/evidence.md) covers receipt encoding, key trust, and checkpoint coverage. [Workflow evidence](specifications/workflow-evidence.md) covers lifecycle records.
- [Replay](specifications/replay.md) and [workflow replay](specifications/workflow-replay.md) distinguish recorded decisions from hypothetical results.
- [Bounded verification](specifications/verification.md) and [workflow verification](specifications/workflow-verification.md) explain finite models, counterexample reproduction, and resource limits.

## Integration and compatibility

- [MCP integration](specifications/mcp-integration.md) defines the supported stdio wire surface.
- [MCP compatibility matrix](compatibility/mcp-matrix.md) records the tested clients, servers, platforms, and protocol behavior.

## Development and testing

- [Contributing](../CONTRIBUTING.md) lists pinned toolchains, focused checks, and full quality gates. [CI workflow](../.github/workflows/ci.yml)
- [Benchmark methodology](benchmarks/methodology.md) Â· [Measured results](benchmarks/results.md)
- [Brand identity](brand/identity.md) Â· [Workstation design system](design/design-system.md)

## Engineering history

- [Engineering handoff index](engineering/handoffs/README.md) Â· [M9 acceptance](engineering/handoffs/WW-M9-01.md)
- [Engineering handbook](../AGENTS.md) Â· [Active session](../SESSION.md) Â· [Roadmap](../ROADMAP.md) Â· [Backlog](../TODO.md) Â· [Changelog](../CHANGELOG.md)

## Release and preview status

- [Operational maintenance](specifications/operational-maintenance.md) covers readiness, redacted support diagnostics and restart-only deployment changes.
- [Initial release feature scope](release/initial-scope.md) records capability classifications and deployment boundaries.

- [Technical readiness](release/readiness.md) and the [release assurance review](release/review/README.md) document the current release boundary.
- [Packaging and provenance](release/packaging.md), [candidate verification](release/preview/candidates.md), and [Actions artifact visibility](release/preview/artifact-visibility.md) describe engineering archives and the current public CI policy.
- [Private preview overview](release/preview/README.md) links the [synthetic toolkit](release/preview/toolkit.md), [evaluator rehearsal](release/preview/evaluator-start.md), [diagnostics](release/preview/diagnostics.md), and [local issue triage](release/preview/triage.md). The [owner authorization record](release/preview/authorization.md) remains **HOLD**.
