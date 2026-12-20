# Writwell engineering handbook

Writwell is a local-first, contract-driven security runtime for autonomous AI agents. An Agent Execution Contract defines the operator's authority for mediated actions. The runtime design uses deterministic authorization, request-bound approval, durable session state and independently verifiable evidence.

## Session initialization

Follow this order at the start of every engineering session and after context compaction.

1. Read this handbook completely.
2. Read [SESSION.md](SESSION.md) completely.
3. Read [ROADMAP.md](ROADMAP.md).
4. Read [TODO.md](TODO.md).
5. Inspect relevant recent entries in [CHANGELOG.md](CHANGELOG.md).
6. Use the [documentation index](docs/README.md) to find the relevant specifications.
7. Read the applicable architecture decisions and security documents.
8. Inspect Git status, the branch, recent commits and upstream synchronization.
9. Identify the single active task authorized for the session.
10. Reconcile documentation with code, tests and Git history before changing anything. Investigate and record discrepancies.

A listed next task is a recommendation until authorized. Preserve existing user changes and never infer task completion from conversation history alone.

## Context recovery

Repeat initialization. Inspect changes already present and separate verified work from unfinished edits. Restore the task's acceptance criteria from its tracking entry. Resume at the last verified checkpoint and rerun checks when their previous results are uncertain. Record discrepancies in the live session file. Preserve unrelated work and accepted architecture throughout recovery.

## Canonical documentation

| Source | Owns |
| --- | --- |
| [AGENTS.md](AGENTS.md) | Permanent engineering rules |
| [SESSION.md](SESSION.md) | Current operational state |
| [ROADMAP.md](ROADMAP.md) | Milestones and exit criteria |
| [TODO.md](TODO.md) | Prioritized tasks and dependencies |
| [CHANGELOG.md](CHANGELOG.md) | Historical changes |
| [README.md](README.md) | Public-facing introduction and capability status |
| [Specifications](docs/README.md#product-specifications) | Canonical technical behavior |
| [Architecture decisions](docs/README.md#architecture-decision-records) | Decision rationale and status |
| [Security documentation](docs/README.md#security) | Threat model and supported claims |
| [Archived handoffs](docs/engineering/handoffs/README.md) | Task evidence and transition context |

Use relative links and stable task IDs. Update the owner document when architecture, setup, behavior or guarantees change.

## Engineering boundaries

- Keep policy semantics in the contract crate. The runtime, CLI, API, verification tools and frontend consume those semantics or their results. Keep dependencies acyclic.
- Deny before dispatch, fail closed for unsupported security-sensitive operations and keep authorization independent of model judgment. Treat client and upstream input as untrusted.
- Bind approvals to the request and context, and reserve budgets atomically before forwarding. Design for crashes, uncertain execution and concurrent requests.
- Treat scoped MCP credentials and operator authority as separate bindings. Resolve them through the existing SQLite owner and recheck current scope and revocation at the final attempt.
- Route each ingress through the existing durable attempt and dispatch permit. Only a trusted configuration revision may select an egress address. Keep ingress credentials and upstream credential references independent and preserve conservative recovery across transport loss.
- Bind workflow context through trusted gateway configuration. Keep workflow lifecycle, reservations and signed receipts under the existing SQLite owner.
- Keep managed configuration under the existing SQLite owner. A bound snapshot is immutable for the life of its context. Treat activation as a choice for future contexts and administrative restrictions as reductions in authority.
- Keep HTTPS deployment maintenance restart-only. Verify the signed launch selection before discovery and preserve the original bootstrap identity. Close affected contexts before selecting replacement trust or credentials. Keep process diagnostics scoped to the authenticated owner and separate from signed evidence.
- Limit guarantees to mediated operations and state explicit assumptions for evidence and verification.
- Use strict TypeScript, Cargo formatting and Clippy. Prefer clear domain types, narrow interfaces and existing dependencies. Document a material dependency addition and keep lockfiles reproducible.
- Never commit secrets, private runtime data, raw conversations or private evidence. Use fabricated fixtures with explicit labels for tests.
- Label capabilities implemented, planned, experimental or unsupported. Record verification only when performed and keep failed checks visible.

## Development and task completion

Use the commands in [CONTRIBUTING.md](CONTRIBUTING.md), including format, lint, tests, build and documentation checks. Add tests for implemented behavior and regressions. Never replace a failing assertion simply to pass a build.

Work on one authorized task at a time. Record scope and acceptance criteria, implement in reviewable increments, run applicable checks, and update the live session and backlog at significant checkpoints. Update the changelog for tangible changes and archive a handoff at task completion or a substantial transition.

Inspect staged changes for scope, generated files and sensitive data. Use conventional commit messages and the configured authorized identity. Push only when authorized. Preserve history and attribution. Obtain explicit authorization before public releases, production deployments or destructive operations.

A task is done when its applicable acceptance criteria are verified, documentation matches reality and outstanding gaps are recorded. Report deliverables, commands and actual results, blockers, commits, remote or CI status where relevant, and the working tree state. End at the authorized milestone.
