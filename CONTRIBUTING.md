# Contributing

Use the active task and accepted decisions in the [engineering handbook](AGENTS.md). Review changes affecting authority, persistence, receipts or deployment against the [threat model](docs/security/threat-model.md). Keep user changes intact and use synthetic fixtures for test data.

## Toolchains

- Rust 1.100.1 is the pinned toolchain and minimum supported version. Install rustup with the MSVC host tools on Windows or a native toolchain on Linux. The repository requests rustfmt and Clippy through rustup.
- Node.js 22.17.0 and pnpm 10.12.4 are the project baselines. CI uses the same versions. Install pnpm with `npm install --global pnpm@10.12.4` if needed. PowerShell can use `pnpm.cmd` if execution policy blocks the PowerShell shim.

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

The [README](README.md#run-the-real-gateway-demonstration) includes the PowerShell command for running the pinned Node 24 test with Node 22 installed.

Run the real workstation acceptance after building the frontend and the crash-checkpoint binary above. Install Chromium with `--with-deps` on Linux when its system dependencies are absent.

```sh
pnpm --dir integration/mcp exec playwright install chromium
pnpm --dir integration/mcp test:browser
```

For M6, run `node --test integration/mcp/adversarial.test.mjs` and the [Python interoperability fixture](docs/compatibility/mcp-matrix.md). The [benchmark methodology](docs/benchmarks/methodology.md) and [candidate guide](docs/release/packaging.md) contain the release checks.

Submit coherent, reviewable commits with the relevant tests and documentation. State actual checks and blockers in the handoff. Use `git diff --check` before committing, and keep secrets, generated output, databases and private evidence out of Git. Keep dependency lockfiles under version control.
