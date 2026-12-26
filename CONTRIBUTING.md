# Contributing

Use the active task and accepted decisions in the [engineering handbook](AGENTS.md). Review changes affecting authority, persistence, receipts or deployment against the [threat model](docs/security/threat-model.md). Keep user changes intact and use synthetic fixtures for test data.

## Toolchains

- Rust 1.100.1 is the pinned toolchain and minimum supported version. Install rustup with the MSVC host tools on Windows or a native toolchain on Linux. The repository requests rustfmt and Clippy through rustup.
- Node.js 22.17.0 and pnpm 10.12.4 are the frontend baselines. Full MCP interoperability uses Node.js 24.23.0. Install pnpm with `npm install --global pnpm@10.12.4` if needed. PowerShell can use `pnpm.cmd` if execution policy blocks the PowerShell shim.
- The source launcher and package tooling use Python 3.13+. Follow the [local workstation startup guide](docs/workstation.md#local-source-launcher) to build once and run fresh synthetic state.

## Quality gates

Run from the repository root.

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features
cargo build --locked --workspace
cargo run -p writwell-cli --locked -- --help
cargo run -p writwell-cli --locked -- --version
pnpm --dir frontend install --frozen-lockfile
pnpm --dir frontend format:check
pnpm --dir frontend lint
pnpm --dir frontend typecheck
pnpm --dir frontend test
pnpm --dir frontend build
node scripts/check-docs.mjs
```

The MCP demonstration and gateway regressions also run on Windows and Linux. Use Node 24.23.0 for this test workspace. The existing workstation remains pinned to Node 22.

```sh
cargo build --locked -p writwell-cli
cargo build --locked -p writwell-runtime --example m3_checkpoint --features test-checkpoints
pnpm --dir integration/mcp install --frozen-lockfile
pnpm --dir integration/mcp test
```

To run the focused [README demonstration](README.md#run-the-real-gateway-demonstration) with Node 22 still on your Windows PATH, use the pinned Node 24 package after the frozen integration install.

```powershell
npm.cmd exec --yes --package=node@24.23.0 -- node --test --test-name-pattern "real signed evidence verifies offline" integration/mcp/demo.test.mjs
```

Run the real workstation acceptance after building the frontend and the crash-checkpoint binary above. Install Chromium with `--with-deps` on Linux when its system dependencies are absent.

```sh
pnpm --dir integration/mcp exec playwright install chromium
pnpm --dir integration/mcp test:browser
```

For defensive regression coverage, run `node --test integration/mcp/adversarial.test.mjs` and the [Python interoperability fixture](docs/compatibility/mcp-matrix.md). The [benchmark methodology](docs/benchmarks/methodology.md) and [candidate guide](docs/release/packaging.md) contain the release checks.

## Repository layout

| Path | Purpose |
| --- | --- |
| [crates](crates/) | Rust CLI, runtime, contract, storage, evidence, analysis, and operator API |
| [frontend](frontend/) and [assets](assets/) | React workstation and shared brand assets |
| [contracts](contracts/), [verification](verification/), and [integration](integration/) | Synthetic policies, finite scenarios, and real MCP and browser fixtures |
| [scripts](scripts/) | Documentation validation, preview tooling, and candidate packaging |
| [docs](docs/) | Guides, specifications, security evidence, and engineering history |

Submit coherent, reviewable commits with the relevant tests and documentation. State actual checks and blockers in the handoff. Use `git diff --check` before committing, and keep secrets, generated output, databases and private evidence out of Git. Keep dependency lockfiles under version control.
