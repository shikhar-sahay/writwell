<img src="assets/brand/monogram-dark.svg" alt="" width="64" height="64">

# Writwell

**Autonomy, duly authorized.**

Writwell is a contract-driven security runtime in development for autonomous AI agents. The M0 foundation consists of a Rust CLI, a static operator workstation and the specifications for the system that will enforce execution contracts.

## Overview

An agent may have access to a powerful tool without being authorized to use it on every resource or at every step of a task. Writwell is designed to mediate supported MCP requests and decide whether the operator's contract authorizes each action.

An **Agent Execution Contract (AEC)** specifies resources, actions, denials, approvals and session constraints. The planned runtime evaluates it deterministically. Shared semantics will also support stateful authorization, execution evidence, offline replay and bounded invariant checks.

Provisional specification example for M1. M0 cannot load or evaluate contracts.

```yaml
api_version: writwell.aec/v1alpha1
id: review-notes
revision: 1
objective: Review a local project note.
permissions:
  - server: project-fs
    action: read_text_file
    resource: notes/overview.txt
denials: []
approvals: []
session:
  max_dispatches: 2
```

## Architecture

The diagram shows planned components.

```mermaid
flowchart LR
    Agent["Agent client"] --> Gate["Writwell mediation boundary"]
    Gate --> Tools["Upstream MCP tools"]
    Gate --> Contract["Contract engine"]
    Gate --> State["Session state"]
    Gate --> Evidence["Evidence"]
    UI["Operator workstation"] --> Gate
```

| Capability | Status |
| --- | --- |
| CLI help, version and development status | Implemented |
| Static operator workstation | Implemented |
| Contract compilation and deterministic enforcement | Planned |
| MCP stdio mediation, session budgets and approvals | Planned |
| Signed receipts, policy replay and bounded invariant verification | Planned |
| Host sandboxing and general-purpose data provenance | Unsupported |

## Quickstart

Use Git, rustup with Rust 1.100.1, Node.js 22.17.0 or a later 22.x patch, and pnpm 10.12.4. Windows Rust development requires the MSVC C++ build tools and Windows SDK. Use a native C toolchain on Linux.

```sh
git clone https://github.com/shikhar-sahay/writwell.git
cd writwell
cargo build --workspace --locked
cargo run -p writwell-cli --locked -- --help
cargo run -p writwell-cli --locked -- --version
cargo run -p writwell-cli --locked -- status
```

Run the frontend commands from the repository root. The frozen install uses `frontend/pnpm-lock.yaml`.

```sh
pnpm --dir frontend install --frozen-lockfile
pnpm --dir frontend dev
```

Open the loopback URL printed by Vite. The shell serves static project status. On Windows, run the same commands in PowerShell. Use `pnpm.cmd` if script execution policy blocks `pnpm.ps1`. See [contributing](CONTRIBUTING.md) for local quality checks and the [M0 handoff](docs/engineering/handoffs/WW-M0-01.md) for actual verification.

## Repository structure

| Path | Purpose |
| --- | --- |
| `crates/writwell-cli/` | CLI executable and process smoke tests |
| `frontend/` | React workstation foundation |
| `contracts/examples/` | Illustrative policies for the provisional grammar |
| `docs/` | Architecture, security, product and handoffs |
| `assets/brand/` | Canonical provisional SVG assets |
| `scripts/` | Documentation checks |

## Security scope

The proposed boundary covers supported requests routed through Writwell. M0 does not enforce security policy. The [security policy](SECURITY.md) and [threat model](docs/security/threat-model.md) describe deployment assumptions and out-of-scope behavior.

## Roadmap and documentation

M0 establishes the foundation. M1 and M2 add contract decisions and stdio mediation. M3 adds durable state and approval. M4 adds evidence and verification. M5 and M6 cover the operator workstation, interoperability and release preparation. See the [roadmap](ROADMAP.md).

- [Documentation index](docs/README.md)
- [Product specification](docs/specifications/product.md)
- [Architecture](docs/architecture/overview.md)
- [Execution contract](docs/specifications/execution-contract.md)
- [Engineering handbook](AGENTS.md)
- [Brand identity](docs/brand/identity.md)
- [Contribution and quality checks](CONTRIBUTING.md)

Licensing and public release decisions are pending owner approval.
