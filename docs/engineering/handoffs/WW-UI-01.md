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

## Local acceptance

| Gate | Observed result |
| --- | --- |
| Rust | Formatting, warning-denied Clippy, locked workspace build and CLI help/version passed. 103 tests passed. |
| Frontend | Frozen install, formatting, Biome lint, strict TypeScript, six Vitest tests and production build passed. |
| MCP | 34 Windows integration tests and 20 defensive entries passed against isolated synthetic tools. |
| Python | 37 toolkit and archive-safety tests passed. |
| Chromium | Seven source and seven extracted Windows cases passed. Existing auth, CSRF, scope, revocation, stale revision, lifecycle, management, evidence and analysis checks remained in the suite. |
| Packaged Windows smoke | Four runs passed with zero failures and zero fixture timeouts. The guided tour also completed through browser pairing, exact approval, recovery inspection, anchored evidence verification and sign-out, then removed the runtime workspace. |
| Synthetic offline isolation | Packaged tour and smoke verified 21 receipts, matched nine baseline decisions, reproduced a two-step counterexample, and held the independent upstream count at three before and after offline analysis. |

The private visual review lives in the owner-local `writwell-ui-review/WW-UI-01` sibling directory. Open `index.html` for the before-and-after gallery, `baseline-workflows` and `accepted-workstation` for full captures, and the administration subdirectories for actual managed, workflow and context fixtures. The render review moved the approval decision and history alongside the bound request and put the narrow evidence layout’s receipt ledger first. A second pass on populated administrative fixtures separated configuration review, context controls and workflow history into narrower desktop work areas. The browser checked 1920×1080, 1440×900, 1280×800, 1024×768, 820×1180 and 390×844 viewports. Chromium sampled five text pairs in both appearances, with the lowest measured ratio 6.43:1. Keyboard, native modal focus, Escape and reduced motion were exercised. Coverage is limited to these checks and does not establish full WCAG conformance.

The evidence explorer paged through 110 real receipts from 36 isolated tool invocations. The largest page contained eight receipts and the compact table scrolled inside its container. All workstation network requests in the new browser case stayed on the local origin.

| Production payload | Baseline | WW-UI-01 |
| --- | ---: | ---: |
| Initial JavaScript, gzip | 85.34 kB | 87.67 kB |
| Initial CSS, gzip | 3.69 kB | 5.73 kB |
| Lazy Evidence chunk, gzip | 3.42 kB | 3.53 kB |
| Lazy analysis chunk, gzip | 3.88 kB | 4.10 kB |

The added CSS covers the second appearance, responsive layout, reviewer controls and the launcher. Nine loopback reloads per build in Chromium 148 produced median live Overview availability of 72.2 ms before and 74.5 ms after, and median first contentful paint of 40 ms on both builds. This is a small local synthetic comparison. Early layout shift reached 0.0581 on some redesign loads as live content appeared, versus at most 0.00001 before. Raw samples are in the local `loopback-performance.json`.

The second local Windows ZIP for `81fb732664e52e6f2280a02739a559f2a5c00644` is `writwell-0.1.0-dev.0-81fb732664e5-windows-x86_64.zip`, 9,170,108 bytes, SHA-256 `55f4e8cd439eac710dbd19fd79551465ac9f4cb99ec56ebb8abcf4139cb823c3`. The manifest SHA-256 is `37e7eebf99ec540ca9573462ee0b95e904b6132de09fc2bf88c1517eeb967091`. It has its own local verification record under `local-windows-final` in the review directory. On that implementation seven source and seven extracted browser cases passed again, with four clean smoke runs and a successful guided tour. The first rehearsal archive remains in `local-windows`.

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

## Hosted findings and corrections

[Run 50875978978](https://github.com/shikhar-sahay/writwell/actions/runs/50875978978) on `81fb732664e52e6f2280a02739a559f2a5c00644` passed ten jobs. The Windows MCP crash fixture timed out waiting for its checkpoint. The Windows package passed verification, four smoke runs and runtime integration before Chromium timed out looking for the insecure counterexample. Source and packaged Chromium and the crash fixture all passed locally on that revision.

Verification had a race between replacing an example asynchronously and immediately submitting the previous scenario. The corrected frontend announces the load and gates both Run and Validate until the new example arrives. A browser regression holds the real example response, asserts that Run is disabled, then lets the response through and observes the expected real counterexample. The crash test now waits for the preceding gateway to exit and confirms the new gateway's non-dispatching discovery response before timing the same checkpoint. Its timeout, recovery expectations and independent effect assertions are preserved. Rust, MCP runtime behavior and API semantics are unchanged.

The delayed-response regression failed against the extracted earlier Windows archive because Run was enabled while the scenario response was held. The fixed source passed all seven browser cases. On the corrected local Windows archive the doctor and interactive tour passed through browser approval, recovery, offline verification and workspace cleanup. The [replacement hosted run](https://github.com/shikhar-sahay/writwell/actions/runs/50879890803) targets `5b5b078ca21b37a34090541318177f0de82cde85`.

The corrected local Windows ZIP is `writwell-0.1.0-dev.0-5b5b078ca21b-windows-x86_64.zip`, 9,170,179 bytes, SHA-256 `e68d71b480c764fc692e18e31f8d717a10c3d4896b0a8eb95586709bfc574dea`. The manifest SHA-256 is `e8fdeb3e1697a277262e56b58f4c675adc336299cc6d0d98dfc8de680ef5dac3`. The archive and its independent verification record are in `owner-candidate-windows` under the local review directory.

## Final hosted acceptance

All 12 jobs in [run 50879890803](https://github.com/shikhar-sahay/writwell/actions/runs/50879890803) passed on `5b5b078ca21b37a34090541318177f0de82cde85`. This includes Rust, source and packaged Chromium, native packaging and MCP interoperability on Windows and Ubuntu, and the existing frontend, documentation, tooling and advisory jobs. Ubuntu performed private container acceptance on image `sha256:e227c6bdd6213c51bec51d5398bebf78104ac1b8296b0dd27cb8deee3ac31e2b`, running as UID/GID 65532. Both native package jobs ran clean extracted smoke, four repeated runs, seven Chromium scenarios and independent Python interoperability.

The configured verifier rechecked the inner archive, embedded source, inventory, native architecture, notices and manifest. The outer GitHub wrapper digest was checked against authenticated metadata before inspecting its contents. The [WW-UI-01 registry](../../release/preview/ww-ui-01-verified.json) records the packages separately from frozen M11.

| Platform | Artifact ID | Archive bytes | Archive SHA-256 | Manifest SHA-256 |
| --- | ---: | ---: | --- | --- |
| Windows x86-64 | 17473752559 | 9,167,602 | `e98fe419f7f3cd02ee0135ef32bd9426113179ea410c1aba76dcf0eca1c7a3b0` | `a88efd52a4f3d7296c117c18ef1c270886c0e0b90468fa9b00f03fcca947b960` |
| Ubuntu 24.04 x86-64 | 17470814767 | 9,808,745 | `b2f69a11639b03df6bcf0f54d28ce97845e4ca5121433cf6f9dd921206c370f3` | `5382ea69ab3a9237c478293863e15aae6fde97bb7148ce6cbe25e14b334bfa88` |

A fresh local extraction of the downloaded Windows archive passed doctor and the packaged smoke. Verified wrapper digests and expiry are recorded under `accepted-hosted` in the local review directory. CI provenance is recorded. Signed build attestations and independent native rebuild equivalence remain unestablished. The frozen M11 archived bytes were rehashed and matched the original Windows and Ubuntu digests.

The implementation history is `a47f67f` for the redesigned shell and workspaces, `ca05b60` for private candidate identity and design documentation, `81fb732` for the populated administrative refinement, `e2ba1db` for the test readiness correction, and `5b5b078` for the verification example correction. The superseded first run was cancelled to release the CI concurrency slot. The second run’s two Windows failures are recorded above. The final documentation closeout uses the repository’s docs-only CI convention.

The engineering candidates are private and ready for the owner’s visual and hands-on review. External evaluation and distribution remain on HOLD.
