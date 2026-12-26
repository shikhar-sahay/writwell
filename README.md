<div align="center">
  <img src="assets/brand/monogram-dark.svg" alt="" width="56" height="56">
  <h1>writwell.</h1>
  <p><strong>Autonomy, duly authorized.</strong></p>
  <p>An MCP gateway that governs agent tool calls, signs authorization and execution records, and supports offline replay and verification.</p>
</div>

[![M9 engineering acceptance verified](docs/images/badges/m9-verified.svg)](docs/engineering/handoffs/WW-M9-01.md) [![MCP 2026-07-28 stdio tools](docs/images/badges/mcp-stdio.svg)](docs/compatibility/mcp-matrix.md)

[Quick start](#quick-start) · [Architecture](#how-writwell-works) · [Documentation](#documentation) · [Project status](#project-status)

Agents can ask tools to read files, write records, or call services. Writwell gives operators a place to decide which of those actions may run. Before forwarding a call, the gateway checks the exact server, tool, action, and resource. Those rules live in an [Agent Execution Contract (AEC)](docs/specifications/execution-contract.md).

## What Writwell does

| Capability | How it works |
| --- | --- |
| Govern tool execution | Exact policy rules, pinned tool schemas, and managed executable and script identity checks constrain eligible calls. Immutable policy and server revisions form configuration snapshots. |
| Manage durable authority | The gateway records budget reservations and consumes single-use approvals bound to exact requests. Opt-in multi-context mode adds session, workflow, and owner-wide limits, confidentiality inherited across workflows and checked on transfers, scoped operator roles, and targeted revocation. |
| Inspect and verify | The authenticated loopback workstation supports live review and administration. Signed receipts support independent verification, baseline and counterfactual replay, and checks against finite policy scenarios. |

## How Writwell works

```mermaid
flowchart LR
    Agent["Agent / MCP client"] -->|"MCP over stdio or loopback HTTP"| Gateway["Writwell MCP gateway"]
    Gateway --> Authority["Authorize and reserve in SQLite"]
    Authority -->|"Committed attempt"| Dispatch["Gateway dispatch"]
    Dispatch --> Upstream["Pinned upstream MCP servers"]
    Registry["Policy and server registry"] --> Authority
    Operator["Operator workstation"] -.->|"Review and administer"| Authority
    Authority -->|"Signed records"| Evidence["Evidence bundle"]
    Evidence --> Analysis["Offline verification and replay"]
```

The gateway owns dispatch. The workstation sends authorized operator actions to the gateway over a separate local channel. Offline tools read artifacts and evaluate models. [System architecture](docs/architecture/overview.md)

## Quick start

### Build from source

Use a local checkout with the pinned Rust toolchain and host build prerequisites. From the repository root, build the CLI and validate an example contract. [Toolchains and prerequisites](CONTRIBUTING.md#toolchains)

```sh
cargo build --locked -p writwell-cli
cargo run --locked -p writwell-cli -- contract validate contracts/examples/local-read.yaml
```

The binary is `target/debug/writwell` on Linux and `target\debug\writwell.exe` on Windows. Use that path in the following examples if `writwell` is outside your PATH.

### Run the real gateway demonstration

Use Node.js 24.23.0 and pnpm 10.12.4 for the MCP fixture. Run these commands from the checkout after building the CLI. [Full test suite and PowerShell notes](CONTRIBUTING.md#quality-gates)

```sh
cargo build --locked -p writwell-runtime --example m3_checkpoint --features test-checkpoints
pnpm --dir integration/mcp install --frozen-lockfile
node --test --test-name-pattern "real signed evidence verifies offline" integration/mcp/demo.test.mjs
```

The [synthetic policy](integration/mcp/fixtures/contract.yaml) allows a write to `allowed.txt`, denies `denied.txt`, and requires approval for `approval.txt`. The fixture starts the real gateway and a counting upstream, checks that the denied call produces zero upstream calls, and approves the pending request through the operator channel. The client resubmits the exact request to use the grant. The same run observes crash recovery and verifies the resulting evidence offline.

### Start the operator workstation

Build the workstation with Node.js 22.17.0 and pnpm 10.12.4. Use a trusted `gateway.json` with durable state and operator credentials already initialized. Configure your MCP client to launch `writwell gateway serve --config gateway.json` before opening the workstation for live operations. [Gateway setup](docs/specifications/gateway-configuration.md#durable-security) · [Workstation guide](docs/workstation.md#launch)

```sh
pnpm --dir frontend install --frozen-lockfile
pnpm --dir frontend build
writwell workstation serve --config gateway.json --assets frontend/dist
```

Open the printed loopback URL and enter the one-use code from the terminal.

### Inspect signed evidence

As the gateway owner, stop the gateway before export. Use new output paths and retain the trusted key and checkpoint independently of the bundle. [Evidence trust and replay capture](docs/specifications/evidence.md)

```sh
writwell evidence key --config gateway.json --out trusted-key.json
writwell evidence checkpoint --config gateway.json --out checkpoint.json
writwell evidence export --config gateway.json --out evidence.json
writwell evidence verify --bundle evidence.json --trusted-key trusted-key.json --checkpoint checkpoint.json
```

## Security model

Writwell governs calls routed through its configured gateway. It relies on trusted upstream executables, accurate tool bindings and classification metadata, and protected local state. Direct tool access and host-level information flow are outside that boundary.

If a call is interrupted after dispatch may have begun, its outcome can remain unknown. The reservation stays charged, and Writwell does not automatically retry it. A trusted key verifies signed records, and an independently retained checkpoint establishes coverage through its sequence. Bounded verification covers the declared model and search limits. [Threat model](docs/security/threat-model.md) · [Supported claims](docs/security/claims.md)

## Documentation

| I want to… | Start here |
| --- | --- |
| Run Writwell locally | [CLI reference](docs/specifications/cli.md) · [Workstation guide](docs/workstation.md) |
| Define and administer policy | [Execution contracts](docs/specifications/execution-contract.md) · [Managed configuration](docs/specifications/managed-configuration.md) · [Multi-context authority](docs/specifications/multi-context-authority.md) |
| Investigate a decision | [Evidence](docs/specifications/evidence.md) · [Replay](docs/specifications/replay.md) · [Bounded verification](docs/specifications/verification.md) |
| Integrate or contribute | [MCP compatibility](docs/compatibility/mcp-matrix.md) · [Development and tests](CONTRIBUTING.md) · [CI workflow](.github/workflows/ci.yml) |
| Check engineering evidence | [Benchmarks](docs/benchmarks/results.md) · [Engineering handoffs](docs/engineering/handoffs/README.md) · [Full documentation](docs/README.md) |

## Project status

Engineering acceptance through M11 and the [WW-UI-01 workstation redesign](docs/engineering/handoffs/WW-UI-01.md) is complete. Owner hands-on acceptance of the redesign remains pending. The [initial release feature scope](docs/release/initial-scope.md) is frozen. Writwell supports stdio and Streamable HTTP for the **MCP 2026-07-28 tools subset**. See the [HTTP deployment guide](docs/release/http-deployment.md) for transport behavior and the [operational guide](docs/specifications/operational-maintenance.md) for local diagnostics and restart-only HTTPS maintenance. Verified **Windows x86-64** and **Ubuntu 24.04 x86-64** packages are private engineering artifacts. Package digests and CI records are available in the repository. Provenance is CI-recorded. Signed build attestations were unavailable, and independent native build reproducibility remains unestablished. [M11 acceptance](docs/engineering/handoffs/WW-M11-01.md) · [Private installation guide](docs/release/install.md) · [Package verification](docs/release/preview/candidates.md)

The source repository is intentionally public. This does not authorize distribution of engineering packages or an external evaluation campaign. The private preview remains **HOLD**. Product release and external evaluation require [explicit owner authorization](docs/release/preview/authorization.md).

**Define. Enforce. Verify.**
