<div align="center">
  <img src="assets/brand/monogram-dark.svg" alt="" width="56" height="56">
  <h1>writwell.</h1>
  <p><strong>Autonomy, duly authorized.</strong></p>
  <p>An MCP gateway that governs agent tool calls, signs authorization and execution records, and supports offline replay and verification.</p>
</div>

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

From the root of a trusted checkout, use Python 3.13+, the pinned Rust toolchain and native build tools, Node.js 22.17+ in the 22 series, and pnpm 10.12.4. [Toolchains and prerequisites](CONTRIBUTING.md#toolchains)

**Windows x86-64 · PowerShell**

```powershell
.\scripts\dev.ps1 start --build
```

**Ubuntu 24.04 x86-64**

```sh
python3.13 scripts/dev.py start --build
```

Open the printed loopback URL and enter the terminal’s one-use code. Press Enter or Ctrl+C in the launcher to stop. Omit `--build` to reuse the same built outputs on later launches. Each launch starts with fresh synthetic state.

![Authenticated workstation showing a permitted synthetic request, a denied request, and the committed evidence head](docs/images/workstation/owner-overview.png)

### Run the real gateway demonstration

```powershell
.\scripts\dev.ps1 demo
```

Follow a permitted write, a denial, an exact-request approval and a restart. The local upstream counts actual effects. The walkthrough includes anchored evidence, replay and bounded verification. On Ubuntu run `python3.13 scripts/dev.py demo`. Use `smoke` for unattended checks and `scope` for the separate workflow revocation fixture. [Guided documents demonstration](docs/workstation.md#guided-documents-demonstration)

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

Engineering acceptance through M11 and the workstation redesign is complete. The [initial release feature scope](docs/release/initial-scope.md) is frozen. Writwell supports stdio and Streamable HTTP for the **MCP 2026-07-28 tools subset**. [MCP compatibility](docs/compatibility/mcp-matrix.md) · [Owner operability handoff](docs/engineering/handoffs/WW-OWNER-01.md)

The source repository is public and has no declared project license. The private preview remains **HOLD**. Product release, package distribution and external evaluation require explicit owner authorization. Historical Actions artifacts predate the current no-upload workflow. [Authorization record](docs/release/preview/authorization.md) · [Artifact visibility](docs/release/preview/artifact-visibility.md)

**Define. Enforce. Verify.**
