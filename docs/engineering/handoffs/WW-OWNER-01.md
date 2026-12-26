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

The final implementation is `84654e97e187339c07296332521f224e7c2c246f`. [Implementation acceptance run](https://github.com/shikhar-sahay/writwell/actions/runs/51922418528). The [first CI run](https://github.com/shikhar-sahay/writwell/actions/runs/51922085593) found [GHSA-fchq-xxfc-3c5m](https://github.com/advisories/GHSA-fchq-xxfc-3c5m) in the MCP test fixture’s transitive Hono 4.13.23 dependency and was cancelled once the replacement was queued. The integration-only override pins 4.13.26. Frozen installation, both npm audits and the focused filesystem SDK test passed after the update.

| Windows gate | Result |
| --- | --- |
| `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings`, `cargo build --locked --workspace` | Passed |
| `cargo test --locked --workspace --all-features`, CLI `--help` and `--version` | 103 tests passed and version `0.1.0-dev.0` |
| Pinned Node 24.23.0 and the serial MCP command in the [project gates](../../../CONTRIBUTING.md#quality-gates) | 34 passed, zero skipped. An earlier nonserial glob showed three timing/protocol failures and a crash deadline failure under concurrent test load. The configured serial command passed those cases with unchanged assertions. |
| `node --test integration/mcp/adversarial.test.mjs` with the extracted Windows candidate | 20 Node test entries passed, including 18 report cases |
| `pnpm --dir frontend install --frozen-lockfile` followed by `format:check`, `lint`, `typecheck`, `test`, and `build` | Passed with six Vitest tests |
| `python -m unittest discover -s scripts -p 'test_*.py'` | 44 passed, including seven launcher tests |
| `pnpm --dir integration/mcp test:browser` | Seven source tests and seven tests against the exact extracted Windows candidate passed |
| `python scripts/dev.py smoke`, `python scripts/dev.py scope` | Passed; independent effect counts described above |
| `node scripts/check-docs.mjs`, `git diff --check` | Passed |

Windows also ran two source launches simultaneously. They reached distinct live loopback listeners. Closing the first released its port while the second still served HTTP. Both removed their state. Ctrl+C on a separate launch returned an interrupted report and removed the exact workspace. The PowerShell doctor worked from a working directory outside the checkout.

### Owner-local Windows candidate

`owner01-local-windows-84654e97e187` is a separate engineering build for Windows x86-64, with a separately recorded archive and manifest.

| Commitment | Value |
| --- | --- |
| ZIP | `writwell-0.1.0-dev.0-84654e97e187-windows-x86_64.zip`, 9,170,702 bytes |
| Archive SHA-256 | `c020fe7fa3510e47ce2512b1512a5e454c402e0cda2a66e1240fda307dd29c51` |
| Manifest SHA-256 | `a74dd21d32a1376ba8c39cf2882eeed27191a7b73bfb7849fe2cf261a4e8fcc5` |

Built with `cargo build --locked --release -p writwell-cli` and `python scripts/candidate.py build --output <owner-local-directory>`. Verified the inner archive and manifest with the candidate registry verifier and extracted it with the expected commit and checksum. `python scripts/test_packaged_preview.py <install> <archive> <commit> <sha256> --runs 4` passed four runs, zero failures and zero timeouts. Forced termination released both the port and the gateway owner lock. Retained resume, interrupted diagnostics, local triage, redaction and cleanup passed. The literal evaluator rehearsal passed using the existing archive verifier. Setup dispatched zero calls. The owner-local candidate has no hosted provenance. The separate hosted builds use the same source identity and have their own digests.

### Hosted package evidence

The Ubuntu 24.04 x86-64 job verified and extracted its own archive, passed four repetitions with zero failures or timeouts, passed all seven extracted-package Chromium tests, completed the literal evaluator rehearsal and passed the independently maintained Python MCP checks. The runner exercised the non-root container with runtime image ID `sha256:19b05e01523ba15684abb9b7dbda115473e6df40520857cc8dd941d9b9585f8e`. [Ubuntu job](https://github.com/shikhar-sahay/writwell/actions/runs/51922418528/job/160532986342)

The Windows x86-64 job verified and extracted its own archive, passed four repetitions with zero failures or timeouts, passed all seven extracted-package Chromium tests, completed the literal evaluator rehearsal and passed the independent Python MCP checks. Both jobs observed 21 anchored receipts, nine matching decisions and three upstream effects before and after analysis. Each packaged verifier checked 364 manifest entries. [Windows job](https://github.com/shikhar-sahay/writwell/actions/runs/51922418528/job/160532986362)

| Hosted archive | Bytes | Archive SHA-256 | Manifest SHA-256 |
| --- | ---: | --- | --- |
| Ubuntu `owner01-ubuntu-84654e97e187` | 9,809,506 | `198541ff2ffe4804cc4be087dac6e3a4af21df7ed096903a7b1f6453f76559e7` | `2290291381871d221a613e9604e57f0735607b62c08d7fae879b57f3251fefea` |
| Windows `owner01-windows-84654e97e187` | 9,168,127 | `6c916a407f3f9d93b4966ee9e04850c46e3df8834aed52572657a9d2b358a975` | `a2cb4e620d7c0b82d191c26b8224ed4d423ac08e6e035690747e2d9a52827476` |

All 12 jobs passed on the exact implementation commit. Both platforms ran 103 Rust tests, 34 serial MCP tests and seven source Chromium tests, plus seven Chromium tests from the extracted candidate. The preview tooling job passed 44 Python tests. The run had zero uploaded artifacts. The [engineering candidate snapshot](../../release/preview/ww-owner-01-engineering.json) keeps hosted and owner-local archive identities distinct. Hosted package integrity was checked on the producing runners. CI retains no downloadable archive for an independent fetch. All four retained archives also matched the historical [M11](../../release/preview/ww-m11-01-verified.json) and [WW-UI-01](../../release/preview/ww-ui-01-verified.json) digests.

### Delivery

- `e18b067133b45e72aee4453dc616f942c747ffcf` adds the launcher, scope witness and source regression tests.
- `53088364af33df8f98cbe0a50d9710857cc00760` improves first-run workstation states.
- `ec4d4618c0a9d3da8a2e17b4ed368e68f5e63180` keeps package and source tests on the runners without artifact uploads.
- `b031b44cdf45d9a14f3e51accf3423f54cb188af` adds the quickstart, real synthetic capture and learning walkthrough.
- `84654e97e187339c07296332521f224e7c2c246f` patches the integration-only advisory and is the verified package source.

This documentation-only closeout records the acceptance evidence. The implementation run applies to the package source commit above.

The owner’s manual checklist is in the [workstation guide](../../workstation.md#guided-documents-demonstration). Inspect the contract, approve one exact synthetic request, interpret a signed receipt and the bounded result, and confirm cleanup. The owner determines whether these steps are understandable without assistance. External evaluation and distribution remain HOLD.
