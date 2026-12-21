# Workstation guide

M10 shows configured stdio and HTTP routes and last observations under Runtime health and Trusted servers. Scoped requests show the recorded ingress and egress, connection generation and configuration snapshot. [Transport and deployment security](specifications/streamable-http.md) describes their authority boundaries.

**Autonomy, duly authorized.** Use the same local gateway and maintained contract you operate through the CLI.

## Launch

Use the [candidate install guide](release/install.md) for an extracted binary and its bundled workstation. Source builds follow below.

From the repository root, build the CLI and React application.

```sh
cargo build --locked -p writwell-cli
pnpm --dir frontend install --frozen-lockfile
pnpm --dir frontend build
```

PowerShell can use `pnpm.cmd` if script execution policy blocks `pnpm.ps1`. Windows runs `target\debug\writwell.exe`. Linux runs `./target/debug/writwell`. Initialize any fresh database and operator authority as described in the [CLI guide](specifications/cli.md). Select replay capture at initialization when the session’s derived authorization metadata may be exported. Keep the gateway running through your existing MCP client.

Run the workstation in another terminal.

```text
writwell workstation serve --config gateway.json --assets frontend/dist --port 3217
```

Open the printed numeric loopback URL and enter the one-use code. If the code expires or the session signs out, restart the workstation for a fresh code. Ctrl+C stops the workstation. The gateway is a separate process. When it disconnects, authenticated offline analysis can continue using selected local artifacts. Reconnect the original gateway through the MCP client to resume live operations.

For development, `pnpm --dir frontend exec vite build --watch` rebuilds the UI. Restart the HTTP process when its trusted asset snapshot changes.

## Navigation and appearance

Use the Operations, Authority and Investigation groups to move between workspaces. Press Ctrl+K on Windows or Linux, or Cmd+K on macOS, to open the command palette. Use the arrow keys and Enter to move to a visible workspace. Escape closes the palette. The sidebar can collapse on desktop. On a compact screen, open it with Toggle navigation.

Settings provides Dark, Light and System appearance and a compact-sidebar preference. Dark is the default. These preferences are local to the browser. Approval, management and other protected actions stay in their review screens and require the existing confirmations. [Design system](design/design-system.md)

## Workflows

| Page | Workflow |
| --- | --- |
| Overview | Check connectivity, durable state, budget, last observed upstream status and recent activity. |
| Live Sessions | Inspect the bound standalone session and its timeline, and explicitly confirm eligible termination. |
| Authorization contexts | In multi-context mode, review visible sessions and workflows, their budgets and confidentiality, and eligible scoped actions. |
| Contracts | Inspect the active compiled rules and source. Validate a draft or compare its compiled fields. |
| Approvals | Review the exact binding, commitment and expiration before issuing, denying or revoking a grant. |
| Replay Lab | Select a signed bundle, trusted key and contract. Compare recorded and hypothetical decisions. |
| Verification | Edit or import a finite scenario. Explore it within limits and reproduce a discovered counterexample. |
| Evidence | Inspect receipts, export artifacts, and verify with independently retained trust inputs. |
| Settings | Inspect operator expiry, storage, capabilities, signing trust and analysis limits. |

## Browser captures

Historical M11 browser captures from the isolated fixture. [Overview](images/workstation/overview.png) · [Bound approval confirmation](images/workstation/approval-confirmation.png) · [Modeled counterexample](images/workstation/counterexample.png) · [Mobile overview](images/workstation/mobile.png)

## Real browser demonstration

The fixture creates isolated live state and sends real operations through the official MCP stdio client. It checks browser approvals, process-kill recovery, signed exports, replay and reproducible counterexamples against the independent upstream invocation log.

```sh
cargo build --locked -p writwell-cli
cargo build --locked -p writwell-runtime --example m3_checkpoint --features test-checkpoints
pnpm --dir frontend build
pnpm --dir integration/mcp install --frozen-lockfile
pnpm --dir integration/mcp exec playwright install chromium
pnpm --dir integration/mcp test:browser
```

Linux browser CI uses Ubuntu 24.04 and installs Chromium system dependencies using `--with-deps`. Screenshot and diagnostic artifacts are under `integration/mcp/test-results/workstation`. Use isolated fixtures for captures. If a review becomes stale, refresh it and confirm the current commitment. If replay data is missing, use a suitable replay-capture trace. See the [workstation security model](security/workstation.md).

The authenticated **Workflow** page shows the configured workflow's committed lifecycle, session, reservation budget, confidentiality influence, approvals, outcomes and evidence head. Use the visible lifecycle action and confirm termination with the exact phrase. The existing event stream refreshes committed changes. [Lifecycle](specifications/workflow-lifecycle.md)

## Managed configuration

Open **Management** on an explicitly managed gateway to inspect persistent server revisions alongside process health and observed catalog differences. Compile and validate local policy text, compare revisions structurally, preview a snapshot and confirm activation for future contexts. **Workflow** shows the bound snapshot and current future default. Management actions refresh from the gateway owner and reject stale revisions. See the [managed configuration guide](specifications/managed-configuration.md).

## Authorization contexts

Open **Authorization contexts** in an M9 owner or scoped workstation.
Owner administrators provision capabilities through the CLI and can assign
roles and revoke scoped sign-ins in the workstation. Reviewers and auditors
see only assigned sessions. Confirmations use the revision observed when the
action was opened. See the [authority guide](specifications/multi-context-authority.md).
