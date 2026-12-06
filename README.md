<img src="assets/brand/monogram-dark.svg" alt="" width="64" height="64">

# Writwell

**Autonomy, duly authorized.**

**Define. Enforce. Verify.**

Writwell is a contract-driven security runtime for autonomous AI agents. M2 mediates configured tool calls over local MCP stdio and enforces Agent Execution Contracts before dispatch. The operator workstation displays milestone status.

An **Agent Execution Contract (AEC)** defines the server, tool, action and resource combinations an operator permits or denies. It can require approval for an exact request, bound the lifetime and reservation budget of a session, and govern transfers to named destinations using trusted classification metadata.

## Run the real gateway demonstration

From the repository root, build the CLI and install the pinned integration packages. The official SDK client exercises Writwell against both an instrumented MCP server and the independent filesystem server. The filesystem fixture uses a disposable temporary directory. The allowed write returns the real upstream result, and the denied write leaves the invocation count at one and the prohibited file absent.

```sh
cargo build --locked -p writwell-cli
pnpm --dir integration/mcp install --frozen-lockfile
pnpm --dir integration/mcp test
```

The integration suite uses Node 24.23.0. In PowerShell, use `pnpm.cmd` if script execution policy blocks `pnpm.ps1`. If the existing Windows Node installation is 22, run the test through the pinned Node 24 package with `npm.cmd exec --yes --package=node@24.23.0 -- node --test integration/mcp/demo.test.mjs`.

Use `writwell gateway validate --config <path>` for offline checks, `gateway inspect` to review candidate fingerprints and `gateway serve` to run stdio mediation. The [gateway configuration specification](docs/specifications/gateway-configuration.md) explains enrollment and provides the tested configuration fixture.

## Offline contract quickstart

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
| MCP 2026-07-28 stdio mediation and pinned tool binding validation | Implemented in M2 |
| Durable state and authenticated one-use approval grants | Planned for M3 |
| Signed receipts, counterfactual replay and bounded invariant verification | Planned for M4 |
| Host sandboxing and general-purpose data provenance | Outside project scope |

The gateway derives exact resource labels from validated arguments and trusts operator-controlled tool bindings and confidentiality metadata. Upstream filesystem access and effects remain the executable's responsibility. The [threat model](docs/security/threat-model.md) describes the limits of this boundary.

## Repository structure

| Path | Purpose |
| --- | --- |
| `crates/writwell-core/` | Validated identities and normalized request values |
| `crates/writwell-contract/` | Compilation, canonical identity, evaluation and in-memory state |
| `crates/writwell-mcp/` | Bounded MCP JSON-RPC and stdio framing |
| `crates/writwell-runtime/` | Trusted bindings and supervised, permit-gated dispatch |
| `crates/writwell-cli/` | Gateway and offline contract commands |
| `integration/mcp/` | Official SDK and independent filesystem interoperability tests |
| `contracts/examples/` | Synthetic, runnable contract fixtures |
| `frontend/` | Static React workstation |
| `docs/` | Specifications, architecture, security and engineering handoffs |
| `assets/brand/` | Canonical provisional SVG assets |
| `scripts/` | Documentation checks |

See the [roadmap](ROADMAP.md), [documentation index](docs/README.md), [engineering handbook](AGENTS.md), [quality gates](CONTRIBUTING.md) and [M2 handoff](docs/engineering/handoffs/WW-M2-01.md).

Licensing and public release decisions require owner approval.
