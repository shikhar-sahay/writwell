<img src="assets/brand/monogram-dark.svg" alt="" width="64" height="64">

# Writwell

**Autonomy, duly authorized.**

**Define. Enforce. Verify.**

Writwell is a contract-driven security runtime in development for autonomous AI agents. M1 compiles Agent Execution Contracts and evaluates exact requests against deterministic policy. The operator workstation displays milestone status.

An **Agent Execution Contract (AEC)** defines the server, tool, action and resource combinations an operator permits or denies. It can require approval for an exact request, bound the lifetime and reservation budget of a session, and govern transfers to named destinations using trusted classification metadata.

## Quickstart

Use Rust 1.100.1, Node.js 22.17.0 or a later 22.x patch, and pnpm 10.12.4. Windows requires the MSVC C++ build tools and Windows SDK. Linux requires a native C toolchain.

```sh
git clone https://github.com/shikhar-sahay/writwell.git
cd writwell
cargo build --workspace --locked
cargo run -p writwell-cli --locked -- --help
cargo run -p writwell-cli --locked -- status
cargo run -p writwell-cli --locked -- contract validate contracts/examples/local-read.yaml
cargo run -p writwell-cli --locked -- contract inspect contracts/examples/approved-update.yaml --json
cargo run -p writwell-cli --locked -- contract digest contracts/examples/local-read.yaml
```

Evaluate the synthetic read request at a caller-supplied Unix timestamp.

```sh
cargo run -p writwell-cli --locked -- contract evaluate contracts/examples/local-read.yaml --server project-fs --tool read_text_file --action read --resource notes/overview.txt --session review-1 --request request-1 --classification public --at 100 --json
```

Evaluation uses a fresh session snapshot and returns a policy decision. It makes no reservation or upstream request. Use `writwell contract --help` for options. See the [execution contract specification](docs/specifications/execution-contract.md#cli) for exit codes and JSON output.

Run the workstation from the repository root and open the loopback URL printed by Vite. PowerShell can use `pnpm.cmd` if script execution policy blocks `pnpm.ps1`.

```sh
pnpm --dir frontend install --frozen-lockfile
pnpm --dir frontend dev
```

## Capabilities

| Capability | Status |
| --- | --- |
| Strict YAML compilation, canonical SHA-256 identity and deterministic authorization | Implemented in M1 |
| In-memory sessions, atomic budget reservations and monotonic confidentiality | Implemented in the M1 contract library |
| Request-bound approval challenges | Implemented in M1 |
| Static operator workstation | Implemented |
| MCP stdio mediation and tool binding validation | Planned for M2 |
| Durable state and authenticated one-use approval grants | Planned for M3 |
| Signed receipts, counterfactual replay and bounded invariant verification | Planned for M4 |
| Host sandboxing and general-purpose data provenance | Outside project scope |

M1 evaluates normalized resource labels and trusts the caller to supply correct time, tool bindings and confidentiality metadata. The [threat model](docs/security/threat-model.md) describes the limits of this boundary.

## Repository structure

| Path | Purpose |
| --- | --- |
| `crates/writwell-core/` | Validated identities and normalized request values |
| `crates/writwell-contract/` | Compilation, canonical identity, evaluation and in-memory state |
| `crates/writwell-cli/` | Offline contract commands and process tests |
| `contracts/examples/` | Synthetic, runnable contract fixtures |
| `frontend/` | Static React workstation |
| `docs/` | Specifications, architecture, security and engineering handoffs |
| `assets/brand/` | Canonical provisional SVG assets |
| `scripts/` | Documentation checks |

See the [roadmap](ROADMAP.md), [documentation index](docs/README.md), [engineering handbook](AGENTS.md), [quality gates](CONTRIBUTING.md) and [M1 handoff](docs/engineering/handoffs/WW-M1-01.md).

Licensing and public release decisions require owner approval.
