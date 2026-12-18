<img src="assets/brand/monogram-dark.svg" alt="" width="64" height="64">

# Writwell

**Autonomy, duly authorized.**

**Define. Enforce. Verify.**

Writwell is a contract-driven security runtime for autonomous AI agents. The local MCP gateway mediates configured tools with durable authorization, single-use human approval and crash recovery. The authenticated local workstation lets operators review approvals, inspect durable sessions and signed evidence, replay traces and check bounded policy scenarios.

An **Agent Execution Contract (AEC)** defines the server, tool, action and resource combinations an operator permits or denies. It can require approval for an exact request, bound the lifetime and reservation budget of a session, and govern transfers to named destinations using trusted classification metadata.


The opt-in [M9 multi-context authority](docs/specifications/multi-context-authority.md) is in engineering acceptance. It adds scoped sessions, shared budgets and targeted revocation under a single SQLite owner.

## Install a private candidate

Internal candidates target Windows x86_64 and Ubuntu 24.04 x86_64. Obtain the matching archive through authorized private CI access, verify its expected digest before extraction, and keep the CLI beside the bundled workstation directory. The install guide includes a standalone local demo. [Install guide](docs/release/install.md) · [Release assurance](docs/release/review/README.md)

Writwell mediates the MCP 2026-07-28 stdio tools subset. [Compatibility matrix](docs/compatibility/mcp-matrix.md) · [Security evaluation](docs/security/adversarial-evaluation.md) · [Performance results](docs/benchmarks/results.md)

## Run the real gateway demonstration

From the repository root, build the CLI and install the pinned integration packages. The official SDK client exercises Writwell against both an instrumented MCP server and the independent filesystem server. The filesystem fixture uses a disposable temporary directory. The allowed write returns the real upstream result, and the denied write leaves the invocation count at one and the prohibited file absent.

```sh
cargo build --locked -p writwell-cli
cargo build --locked -p writwell-runtime --example m3_checkpoint --features test-checkpoints
pnpm --dir integration/mcp install --frozen-lockfile
pnpm --dir integration/mcp test
```

The integration suite uses Node 24.23.0. In PowerShell, use `pnpm.cmd` if script execution policy blocks `pnpm.ps1`. If the existing Windows Node installation is 22, run the test through the pinned Node 24 package with `npm.cmd exec --yes --package=node@24.23.0 -- node --test integration/mcp/demo.test.mjs`.

The real approval and crash tests initialize a private database and operator credential, launch the gateway, receive and review a pending challenge, authenticate and confirm approval, resubmit the exact write, and inspect the recovered session after restart. The instrumented upstream independently counts calls. The crash hooks exist in a separate test binary.

For an operator-controlled configuration, initialize durable state before launching the gateway through your MCP client. Run operator commands in a separate terminal while the gateway is ready.

```text
writwell gateway validate --config <path>
writwell gateway inspect --config <path>
writwell storage init --config <path>
writwell operator --config <path> init
writwell gateway serve --config <path>
writwell operator --config <path> approvals list
writwell operator --config <path> approvals show <challenge-id>
writwell operator --config <path> approvals approve <challenge-id>
writwell operator --config <path> executions list
writwell operator --config <path> sessions inspect
```

Approval requires typing `APPROVE <challenge-id>` after reading the exact review record. Resubmit the same tool call after approval. To recover, relaunch with the same configuration and inspect the session and executions again. The [gateway configuration specification](docs/specifications/gateway-configuration.md) explains enrollment and provides the tested configuration fixture.

## Launch the operator workstation

From the repository root, build the CLI and production frontend.

```sh
cargo build --locked -p writwell-cli
pnpm --dir frontend install --frozen-lockfile
pnpm --dir frontend build
```

With the configured MCP gateway running, start the workstation in another terminal.

```text
writwell workstation serve --config gateway.json --assets frontend/dist --port 3217
```

Open the printed numeric loopback address and enter the one-use code shown in the terminal. The gateway owns the database and remains the only process that can dispatch tools. The browser can inspect committed history and review an exact request. An MCP client must resubmit that request to use an eligible grant. See the [workstation guide](docs/workstation.md) for Windows and Linux commands, browser acceptance and artifact handling.

![Workstation overview during the real isolated MCP demonstration](docs/images/workstation/overview.png)

## Manage trusted configurations

Opt in with `managed: true` on a new durable gateway configuration. Admit immutable revisions from trusted local configuration, validate live MCP inventory against pinned schemas, and select validated policy and server revisions as a snapshot. Activation selects a default for future contexts. A running workflow keeps its original binding. Server disable closes new attempts under the same owner. See the [managed configuration guide](docs/specifications/managed-configuration.md) for setup, a real three-server demonstration and security boundaries.

## Verify evidence and analyze a trace

Use `writwell storage init --config <path> --capture-replay` when initializing a new session whose normalized authorization metadata may be included in evidence. The default capture retains commitments and excludes resource labels and raw payloads. Existing M3 state can be upgraded offline with `writwell storage migrate --config <path>`. The activation receipt labels earlier history as unsigned.

Stop the gateway before exporting evidence. Choose protected output locations and retain the checkpoint and trusted public key independently.

```text
writwell evidence key --config gateway.json --out trusted-key.json
writwell evidence checkpoint --config gateway.json --out checkpoint.json
writwell evidence export --config gateway.json --out evidence.json
writwell evidence verify --bundle evidence.json --trusted-key trusted-key.json --checkpoint checkpoint.json --json
writwell replay baseline --bundle evidence.json --trusted-key trusted-key.json --contract contract.yaml --json
writwell replay compare --bundle evidence.json --trusted-key trusted-key.json --contract alternative.yaml --mode sequential --json
writwell verify check --scenario verification/examples/sensitive-transfer.json --out counterexample.json --json
writwell verify reproduce --counterexample counterexample.json --json
```

The included synthetic scenario is intentionally over-permissive and returns exit code 5 with a real model counterexample. The pinned integration suite above demonstrates allowed and denied MCP calls, approval, process termination, anchored evidence, tamper detection and zero new upstream calls during offline analysis. Its fixture runs on Linux and Windows. See the [CLI reference](docs/specifications/cli.md), [signed evidence](docs/specifications/evidence.md), [trace replay](docs/specifications/replay.md) and [bounded verification](docs/specifications/verification.md).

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

## Capabilities

| Capability | Status |
| --- | --- |
| Strict YAML compilation, canonical SHA-256 identity and deterministic authorization | Implemented in M1 |
| In-memory sessions, atomic budget reservations and monotonic confidentiality | Implemented in the M1 contract library |
| Request-bound approval challenges | Implemented in M1 |
| Authenticated local workstation, live approvals, signed evidence and offline analysis | Implemented in M5 |
| MCP 2026-07-28 stdio mediation and pinned tool binding validation | Implemented in M2 |
| Durable authorization, one-use operator grants and conservative crash recovery | Implemented in M3 |
| Signed receipts, independent checkpoints, counterfactual replay and bounded invariant verification | Implemented in M4 |
| Host sandboxing and general-purpose data provenance | Outside project scope |

The gateway derives exact resource labels from validated arguments and trusts operator-controlled tool bindings and confidentiality metadata. Upstream filesystem access and effects remain the executable's responsibility. Direct tool access remains outside this boundary. An interrupted call can have an unknown outcome. Review upstream state before deliberately submitting another operation. The [threat model](docs/security/threat-model.md) describes the remaining assumptions.

## Repository structure

| Path | Purpose |
| --- | --- |
| `crates/writwell-core/` | Validated identities and normalized request values |
| `crates/writwell-contract/` | Compilation, canonical identity, evaluation and in-memory state |
| `crates/writwell-mcp/` | Bounded MCP JSON-RPC and stdio framing |
| `crates/writwell-runtime/` | Trusted bindings, authenticated operator transport and supervised dispatch |
| `crates/writwell-storage/` | SQLite authority, approvals, execution ledger and signed evidence |
| `crates/writwell-evidence/` | Receipt encoding, Ed25519, checkpoint and bundle verification |
| `crates/writwell-verification/` | Offline replay and finite authorization exploration |
| `crates/writwell-cli/` | Gateway, operator and offline analysis commands |
| `integration/mcp/` | Official SDK and independent filesystem interoperability tests |
| `contracts/examples/` | Synthetic, runnable contract fixtures |
| `verification/examples/` | Synthetic finite verification scenarios |
| `crates/writwell-api/` | Authenticated loopback HTTP service, live operator delegation and bounded offline jobs |
| `frontend/` | Connected React operator workstation |
| `docs/` | Specifications, architecture, security and engineering handoffs |
| `assets/brand/` | Canonical provisional SVG assets |
| `scripts/` | Documentation checks |

See the [roadmap](ROADMAP.md), [documentation index](docs/README.md), [engineering handbook](AGENTS.md), [quality gates](CONTRIBUTING.md) and [M5 handoff](docs/engineering/handoffs/WW-M5-01.md).

Licensing and public release decisions require owner approval.

Engineering packages with a bundled preview script support the [synthetic preview toolkit](docs/release/preview/toolkit.md). Private distribution and evaluator access remain subject to the owner authorization record.

Release operators can use the [private candidate registry](docs/release/preview/candidates.md) for offline archive verification and the [local diagnostic workflow](docs/release/preview/diagnostics.md) for synthetic failures.

The [private preview evaluator guide](docs/release/preview/evaluator-start.md) documents a synthetic-only rehearsal. External delivery is controlled by the [owner decision process](docs/release/preview/launch-decision.md).

[Durable workflows](docs/specifications/workflow-security-model.md) connect configured MCP tools through one authorization context, with durable confidentiality, a shared budget and authenticated lifecycle controls. Private distribution still requires the owner’s approval.
