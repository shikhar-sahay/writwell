# WW-UI-01 workstation redesign

WW-UI-01 starts from `c8ab5f46f02fe1c2fff515832b34804e16e30bdd`. The frozen M11 archives remain separately preserved and identified in the [M11 registry](../../release/preview/ww-m11-01-verified.json). This exception to the feature freeze covers workstation presentation and testing. External evaluation and distribution remain on HOLD.

## Audit and implementation

The baseline Chromium fixture exposed disproportionate page headings, a uniform KPI-grid introduction, loosely grouped navigation and long sequences of similarly styled panels. Recent committed evidence sat below runtime detail. Approval controls could be far from the request context on initial layouts. The dark-only appearance offered no working light or system option.

| Route | Work area | Existing data and actions |
| --- | --- | --- |
| Pairing | Local access and one-use code | Auth probe, bootstrap, expiry and logout |
| Overview | Live status rail and committed activity | Runtime, receipts, snapshot and heartbeat updates |
| Live Sessions | Searchable index and durable session inspector | Session, receipt and request reads, confirmed termination |
| Authorization contexts | Scoped authority and administrative sections | Context, workflow, approval, principal and revocation operations |
| Workflow | Committed lifecycle with request history | Workflow status and confirmed lifecycle transitions |
| Approvals | Review inbox, request binding and decision inspector | Approval history and exact revision-bound decisions |
| Contracts | Compiled fields with YAML source, separate draft workspace | Active contract, validation and structural comparison |
| Management | Trusted registry, server and policy revisions, proposals | Existing revision-bound preview, activation and rollback |
| Evidence | Filtered ledger and chain inspector, structured receipt detail | Receipt queries, key/checkpoint/bundle export and offline verification |
| Replay Lab | Trace preparation and recorded versus recomputed results | Offline replay and decision report export |
| Verification | Scenario editor, result summary and modeled steps | Bounded jobs, stored results, counterexample import/export and reproduction |
| Settings | Appearance and workspace preferences above runtime diagnostics | Existing trust, diagnostics and analysis capability information |

The build uses the existing React and TypeScript stack and system fonts. The operator API client, authorization and evidence engines, runtime, databases, and transports remain at the frozen implementation. The command palette contains route navigation only and follows the same scope as the sidebar. [Design system](../../design/design-system.md) · [Operator guide](../../workstation.md)

## Verification

The baseline six Chromium scenarios passed on a real isolated gateway. The redesigned suite retains those assertions and adds a real gateway case for dark, light and system appearance, local persistence, shortcut navigation, focus restoration, compact layouts, sign-out and local-only asset requests. Windows and Ubuntu packaging jobs use the existing archive verifier and packaged browser harness under a distinct WW-UI-01 candidate name. See the live session for exact acceptance status.

The review compares rendered browser captures from the baseline and redesign. Supplemental local measurements use the same Chromium browser, a synthetic gateway and the production asset build. This review does not establish broad assistive technology or production performance coverage.

## First candidate rehearsal

| Gate | Observed result |
| --- | --- |
| Rust | Formatting, warning-denied Clippy, locked workspace build and CLI help/version passed. 103 tests passed. |
| Frontend | Frozen install, formatting, Biome lint, strict TypeScript, six Vitest tests and production build passed. |
| MCP | 34 Windows integration tests and 20 defensive entries passed against isolated synthetic tools. |
| Python | 37 toolkit and archive-safety tests passed. |
| Chromium | Seven source and seven extracted Windows cases passed. Existing auth, CSRF, scope, revocation, stale revision, lifecycle, management, evidence and analysis checks remained in the suite. |
| Packaged Windows smoke | Four runs passed with zero failures and zero fixture timeouts. The guided tour also completed through browser pairing, exact approval, recovery inspection, anchored evidence verification and sign-out, then removed the runtime workspace. |
| Synthetic offline isolation | Packaged tour and smoke verified 21 receipts, matched nine baseline decisions, reproduced a two-step counterexample, and held the independent upstream count at three before and after offline analysis. |

The private visual review lives in the owner-local `writwell-ui-review/WW-UI-01` sibling directory. Open `index.html` for the before-and-after gallery, `baseline-workflows` and `redesigned-workflows` for full captures, and the administration subdirectories for actual managed, workflow and context fixtures. The render review moved the approval decision and history alongside the bound request and put the narrow evidence layout’s receipt ledger first. A second pass on populated administrative fixtures separated configuration review, context controls and workflow history into narrower desktop work areas. The browser checked 1920×1080, 1440×900, 1280×800, 1024×768, 820×1180 and 390×844 viewports. Chromium sampled five text pairs in both appearances, with the lowest measured ratio 6.43:1. Keyboard, native modal focus, Escape and reduced motion were exercised. Coverage is limited to these checks and does not establish full WCAG conformance.

The evidence explorer paged through 110 real receipts from 36 isolated tool invocations. The largest page contained eight receipts and the compact table scrolled inside its container. All workstation network requests in the new browser case stayed on the local origin.

| Production payload | Baseline | WW-UI-01 |
| --- | ---: | ---: |
| Initial JavaScript, gzip | 85.34 kB | 87.60 kB |
| Initial CSS, gzip | 3.69 kB | 5.50 kB |
| Lazy Evidence chunk, gzip | 3.42 kB | 3.54 kB |
| Lazy analysis chunk, gzip | 3.88 kB | 4.02 kB |

The added CSS covers the second appearance, responsive layout, reviewer controls and the launcher. Nine loopback reloads per build in Chromium 148 produced median live Overview availability of 66.1 ms before and 58.2 ms after, and median first contentful paint of 68 ms before and 32 ms after. This is a small local synthetic comparison. Early layout shift reached 0.0581 on three redesign loads as live content appeared, versus at most 0.00001 before. Raw samples are in the local `loopback-performance.json`.

The local Windows ZIP for `ca05b60a75eb37eb899aa859278957f3305ae36f` is `writwell-0.1.0-dev.0-ca05b60a75eb-windows-x86_64.zip`, 9,169,824 bytes, SHA-256 `adb7f7e84a4ec28f9f175f8aa05d92c1f91e0419d136bae078a60e669708148e`. The manifest SHA-256 is `de7aca4f0cce4ee7e43924bfe3147d2418478634b2b4f9180cc03af3e5c3aa69`. It has its own local verification record under `local-windows` in the review directory.

```powershell
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features
cargo build --locked --workspace
cargo run --locked -p writwell-cli -- --help
cargo run --locked -p writwell-cli -- --version
pnpm.cmd --dir frontend install --frozen-lockfile
pnpm.cmd --dir frontend format:check
pnpm.cmd --dir frontend lint
pnpm.cmd --dir frontend typecheck
pnpm.cmd --dir frontend test
pnpm.cmd --dir frontend build
npm.cmd exec --yes --package=node@24.23.0 -- node --test --test-concurrency=1 integration/mcp/demo.test.mjs integration/mcp/workflow.test.mjs integration/mcp/workflow-crash.test.mjs integration/mcp/management.test.mjs integration/mcp/contexts.test.mjs integration/mcp/http.test.mjs
node --test integration/mcp/adversarial.test.mjs
python -m unittest discover -s scripts -p 'test_*.py'
pnpm.cmd --dir integration/mcp test:browser
cargo build --locked --release -p writwell-cli
python scripts/candidate.py build --output <new-private-review-directory>
python scripts/candidate.py verify <archive> --commit <commit> --sha256 <digest> --extract <fresh-parent>
python scripts/test_packaged_preview.py <extracted-directory> <archive> <commit> <digest> --runs 4
node scripts/check-docs.mjs
git diff --check
```

For extracted Chromium the same browser command used `WRITWELL_BINARY` set to the fresh installation’s executable and `WRITWELL_PACKAGED_ACCEPTANCE=1`. The local packaged tour uses [the Windows procedure](../../workstation.md#private-windows-redesign-review).
