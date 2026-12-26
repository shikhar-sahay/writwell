# WW-OWNER-01 Owner operability

## Starting state and scope

The clean Windows checkout was at `01a6bf45525acdefee141d62ed5500797becdff9`. A fast-forward incorporated the owner’s README update at `a7e4269e1d09c2613bd040343e30f0d50e561e07`. Local, tracking and authenticated GitHub main matched. GitHub reported a public repository. The [WW-UI-01 exact-source run](https://github.com/shikhar-sahay/writwell/actions/runs/50879890803) was successful. The M11 runtime and supported feature scope stay frozen.

## Operate locally

Run these from the root of a trusted Windows checkout, with Python 3.13+, the pinned Rust toolchain and native build tools, Node 22.17+ on the 22 series, and pnpm 10.12.4.

```powershell
.\scripts\dev.ps1 doctor
.\scripts\dev.ps1 start --build
.\scripts\dev.ps1
.\scripts\dev.ps1 demo
.\scripts\dev.ps1 smoke
pnpm.cmd --dir integration/mcp install --frozen-lockfile
.\scripts\dev.ps1 scope
```

Run the interactive commands separately. Open the printed loopback URL and enter the short-lived workstation code. Press Enter or Ctrl+C in `start` to stop. Each invocation creates fresh synthetic data. The `demo` prompts guide the real workstation and gateway through the [documents tour](../../workstation.md#guided-documents-demonstration). For an interrupted workspace use `clean <exact-run-name>` with typed confirmation. The offline reports contain selected results and counters. Workspace names and live credentials stay out of exported reports. Pass `--report-dir` with a new path to keep the reports. The [owner source walkthrough](../../learning/owner-walkthrough.md) starts with the request path and continues through durable authority, transports, configuration, evidence, replay and verification.

Ubuntu 24.04 x86-64 uses `python3.13 scripts/dev.py` with the same subcommands. The source path uses the built CLI and production frontend from the checkout. The extracted package retains its archive-verified commands. The launcher’s refusal to reuse missing outputs is intentional. Use `--build` after changing source or switching revisions.

## Implementation and first-run corrections

The launcher reuses the maintained synthetic preview fixture and its process lease, limits and disposal checks. It uses an owned, uniquely created temporary workspace, a pinned Python fixture and an ephemeral loopback listener. A stale or unrelated workspace cannot be adopted or removed by its label alone. The launcher waits for actual MCP discovery and HTTP status. Startup with no demonstration performs zero tool calls. The authenticated operator API, exact approval and durable dispatch path are unchanged.

The workstation now explains pairing expiry, shows empty approval and evidence states with context, keeps replay and verification accessible outside a live gateway session, and distinguishes editing a policy draft from activation. The existing visual design, keyboard navigation, themes and compact layout remain. The README opens with the product, one build-and-run command per platform, and a capture of actual synthetic runtime data.

## Observed behavior

| Check | Windows result |
| --- | --- |
| Local synthetic startup | Gateway discovery 1.031 s, workstation HTTP readiness 1.180 s after fixture setup began. The explicit build took 23.391 s with warm dependencies. |
| Repeat launch | Existing output check 0.039 s, discovery 1.652 s, workstation readiness 1.734 s. Both launches stopped and removed their temporary workspaces. |
| Documents smoke | Three independent effects. Explicit denial, insufficient clearance, budget exhaustion and approval substitution added zero effects. Grant issuance alone left the counter at one. Exact resubmission added one. The recovered unknown execution left one effect and remained charged. |
| Workflow scope | Committed workflow revocation refused the affected scope at three effects before and after. The unaffected context then executed, reaching four. Owner budget used was four. Offline checks left the count at four. |
| Evidence | 21 signed receipts verified with an independently retained key and checkpoint. Wrong key and altered evidence failed verification. A truncated prefix reported incomplete checkpoint coverage. |
| Replay and verification | Nine baseline decisions matched. The comparison first diverged at receipt 3 and labeled hypothetical results. The restrictive model explored 243 states and 972 transitions. The counterexample had two steps and reproduced. The restricted state cap returned inconclusive. Offline analysis left the witness at three. |
| Browser payload | Production entry bundle 87.86 kB gzip compared with 87.67 kB at WW-UI-01. CSS held at 5.73 kB gzip. Local development measurements use synthetic state and warm caches. |
| Guided tour | Browser automation paired three times, approved the exact request, inspected the recovered unknown, verified anchored evidence and signed out. The automation completed in 18.971 s with cleanup. This measures automated progression. The owner guide allows time for reading and inspection. |

## Public source and candidates

[Artifact visibility](../../release/preview/artifact-visibility.md) records the public API checks, historical exposure, containment and owner decision. No repository-level license is declared. Dependency notices remain separate. Future public CI package and Chromium jobs keep acceptance on the runner and log package identity without publishing archives or traces. There is no verified signed build provenance or independent native rebuild. Historical M11 and WW-UI-01 artifacts retain their original registry identities. New engineering outputs use distinct identifiers.

## Verification and handoff

The [project gates](../../../CONTRIBUTING.md#quality-gates) define the full runtime and frontend campaign. Source-specific commands are `python -m unittest discover -s scripts -p 'test_*.py'`, `python scripts/dev.py smoke` and `python scripts/dev.py scope`. Candidate, browser, parity and documentation evidence is recorded at closeout after the implementation run.

The owner’s manual checklist is in the [workstation guide](../../workstation.md#guided-documents-demonstration). Inspect the contract, approve one exact synthetic request, interpret a signed receipt and the bounded result, and confirm cleanup. The owner determines whether these steps are understandable without assistance. External evaluation and distribution remain HOLD.
