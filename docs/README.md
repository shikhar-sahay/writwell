# Writwell documentation

## Getting started

- [Project overview](../README.md) describes current capabilities and quickstart.
- [Contributing](../CONTRIBUTING.md) lists toolchains and quality gates.

## Product specifications

- [Product](specifications/product.md) defines users, workflows and MVP acceptance.
- [Execution contract](specifications/execution-contract.md) defines the implemented M1 grammar, canonical identity, session behavior and decision semantics.
- [Evidence](specifications/evidence.md) defines planned receipt encoding, signing and trust assumptions.
- [Verification](specifications/verification.md) defines offline replay and bounded exploration.
- [MCP integration](specifications/mcp-integration.md) defines the implemented stdio subset and interoperability tests.
- [Gateway configuration](specifications/gateway-configuration.md) defines operator inputs, limits and fingerprint enrollment.
- [Durable authorization](specifications/durable-authorization.md) defines SQLite state, ownership and reservation transactions.
- [Approval authority](specifications/approval-authority.md) defines local credentials and the grant lifecycle.
- [Execution recovery](specifications/execution-recovery.md) defines outcomes and tested crash windows.

## Architecture

- [System overview](architecture/overview.md) covers trust boundaries, dependencies and request handling.

## Security

- [Threat model](security/threat-model.md) records assumptions, mitigations and residual risks.
- [Security policy](../SECURITY.md) describes current scope and reporting expectations.

## Engineering

- [Handbook](../AGENTS.md) governs sessions and engineering work.
- [Live session](../SESSION.md) records the latest checkpoint and next action.
- [Roadmap](../ROADMAP.md), [backlog](../TODO.md) and [changelog](../CHANGELOG.md) track the project at different levels.

## Brand identity

- [Identity](brand/identity.md) specifies palette, typography and provisional marks.

## Architecture decision records

- [0001 Rust workspace](architecture/decisions/0001-rust-workspace.md)
- [0002 Local-first SQLite](architecture/decisions/0002-local-first-sqlite.md)
- [0003 Deterministic authorization](architecture/decisions/0003-deterministic-authorization.md)
- [0004 MCP stdio](architecture/decisions/0004-mcp-stdio.md)
- [0005 Shared semantics](architecture/decisions/0005-shared-policy-semantics.md)
- [0006 Dark-first workstation](architecture/decisions/0006-dark-first-workstation.md)

## Archived handoffs

- [Handoff index](engineering/handoffs/README.md) describes the archive format and lifecycle.
- [WW-M0-01](engineering/handoffs/WW-M0-01.md) records the foundation and its verification.
- [WW-M1-01](engineering/handoffs/WW-M1-01.md) records the compiler, evaluator and delivery verification.
- [WW-M2-01](engineering/handoffs/WW-M2-01.md) records the real gateway and interoperability evidence.
- [WW-M3-01](engineering/handoffs/WW-M3-01.md) records durable authority and process-kill evidence.
