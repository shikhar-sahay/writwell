# Live session

| Field | Value |
| --- | --- |
| Task | WW-M9-01 multi-context authorization |
| Updated | 2026-12-19 IST |
| Branch | main |

## WW-M9-01 acceptance matrix

Local HEAD, tracking ref and authenticated private main were clean and aligned at `53d201c5c3c929995649280237971c2d4e9d75bc`. The [baseline run](https://github.com/shikhar-sahay/writwell/actions/runs/50315502074) passed twelve jobs on `2b9ee338e41d2407b3e531d9d6ab0002c8b04c45`. Rust 1.100.1, Node 22.17.0 and pnpm 10.12.4 are available. M8 demonstrates one session and one optional workflow beneath SQLite schema version 4. Historical artifacts and the HOLD record are unchanged.

### Recovery checkpoint

Recovered local main at `2298b29`, three commits ahead of tracking and authenticated private main. The Git-advertised remote ref and authenticated branch API both returned `53d201c5c3c929995649280237971c2d4e9d75bc`. No M9 implementation had been pushed. The index was empty. Workstation, browser, synthetic fixture and private CI changes were present in the worktree.

Local checkpoints `f050253`, `75a46bc` and `2298b29` contain the authority design, durable owner and executable checks, and the offline analysis. The locked Rust gate passed before the checker addition. Strict Clippy and both new bounded checker tests passed. The recovered Windows subprocess invocation passed with 56 anchored receipts, ten matching baseline decisions, first comparison divergence at receipt 40 and independent counts of 1, 2 and 1. The finite comparison found and reproduced a three-step grant-scope counterexample, expanded the restrictive model to 128 reached states and 693 attempted transitions, and returned inconclusive at a one-state bound. The frontend type check, lint, six tests and build passed. The first scoped Chromium attempt failed before login during vault subprocess shutdown.

| Acceptance area | Recovery status and next evidence |
| --- | --- |
| Contexts and isolation | Implemented and verified in the three-context checkpoint. Additional targeted stale, expiry and substitution cases remain. |
| Hierarchical accounting | Implemented. Shared cap and workflow replacement exercised. Simultaneous ingress contention, exceptional persistence and recovery remain to verify. |
| Confidentiality | Replacement inheritance and restart verified. Cross-session transfer control needs explicit negative coverage. |
| Scoped operators and revocation | CLI fixtures verified reviewer and auditor boundaries. Browser test failed during fixture startup. Role revision, browser revocation, and final-attempt interleavings need targeted coverage. |
| Runtime trust | Admission and launch checks are implemented. Windows script drift suppressed the affected process. Investigate earlier deadline and shutdown observations and repeat with controlled load. |
| Migration and recovery | Schema v5 installed. Exact historical v4 migration and M9 process loss need focused tests. |
| Evidence, replay and model | Anchored replay and restrictive/permissive model demonstrated. Verify privacy, historical bytes, checkpoint coverage and missing metadata cases on the delivery commit. |
| Delivery | No M9 hosted results or engineering artifacts recovered. Finish regression and browser tests, run optimized benchmark and repeats, then push for private Windows and Ubuntu acceptance. |

### Continuation verification

The local real Windows MCP and browser exercises passed. The original three-session demonstration verified 56 anchored receipts with ten matching baseline decisions. A later integration phase verified twelve evaluations across two exact signed policy digests, detected shared clearance in a fresh session, rejected a truncated signed prefix against its trusted checkpoint, and carried hypothetical owner usage of three alongside the observed four. Process loss after a real writer effect preserved the charge and recovered unknown. Explicitly terminated context state survived restart. The authenticated M8 Windows package populated the v4 migration fixture. M9 kept four request records, four consumed units, all 36 signed receipts, the signing identity and the registry byte-for-byte where applicable.

The first M9 implementation at 2d93662 passed hosted Ubuntu MCP and Chromium, Windows Rust and Chromium, documentation, frontend, dependency and tooling checks as of the recovery poll. The [first run](https://github.com/shikhar-sahay/writwell/actions/runs/50373924087) detected a Linux-only Clippy warning in path validation. The following implementation separates local volume validation per platform and reruns the complete hosted matrix. The benchmark's first attempt failed on a relative output path for a private credential. The harness now selects an explicit bounded fixture path.

The pre-closeout security review found that a running scoped workstation
reloaded its credential on each operation. The workstation now pins the
verified scoped login at launch while the gateway rechecks its current
authority. The real Chromium regression kept an existing cookie bound to
the original principal across synthetic credential-file replacement, then
confirmed durable revocation. The optimized stage benchmark passed at
b6768ac. Use the exact successor for final benchmark and artifact evidence.

[Authority and threat model](docs/specifications/multi-context-authority.md)

## WW-M8-01 acceptance matrix

M8 started from the clean private baseline `410452872c32a89b72d4577b8747b39636b7aca5`. [M7 hosted acceptance](https://github.com/shikhar-sahay/writwell/actions/runs/50074577027) passed twelve jobs at `ef0f51827ac1d19aa032e011e877c427d8ae6ab9`.

| Acceptance | Verified result |
| --- | --- |
| Registry, migration and lifecycle | Immutable revisions and snapshots, compatible selection and rollback, old bound authority, exact historical migration and owner serialization verified. |
| Runtime and restrictions | Three pinned processes, overlapping upstream names, schema drift, fresh generations, exact grants, conservative recovery and one-way disable verified. |
| Evidence and analysis | Anchored management history, replay and bounded counterexample verified. Independent counts stayed one, one and one during offline analysis. |
| Operator experience | Authenticated CLI and API, live Chromium management with explicit confirmation, accessible controls, rollback and evidence verified. |
| Performance and private packages | Raw optimized Windows samples preserved. Both exact hosted packages verified and all twelve required CI jobs passed. |
| Owner boundary | HOLD. Engineering artifacts only. No recipients contacted and no distribution. |

Final implementation `2b9ee338e41d2407b3e531d9d6ab0002c8b04c45` passed the [exact hosted run](https://github.com/shikhar-sahay/writwell/actions/runs/50315502074). The separately validated documentation successor preserves candidate identities. [Engineering handoff](docs/engineering/handoffs/WW-M8-01.md) · [Verified registry](docs/release/preview/ww-m8-01-verified.json) · [Benchmark results](docs/benchmarks/results.md#m8-managed-configuration-on-windows)

## WW-M7-01 acceptance matrix

Baseline `f55470120144502b0e3b580bc3647388b6b95ae7` verified clean and synchronized with authenticated private main, ahead/behind 0/0. Initial docs validation passed. The [workflow security design](docs/specifications/workflow-security-model.md) reuses the existing single durable session and multi-upstream dispatch path.

| Acceptance | Proof required | State |
| --- | --- | --- |
| Identity, migration and binding | Immutable opt-in workflow and session alignment. Preserve legacy databases, signing keys, approvals and evidence. Migration rollback and incompatible config tests. | Verified |
| Lifecycle and operator authority | Authenticated creation, activation, pause, resume, termination and clock-driven expiry. Stale revision and concurrent reservation tests. | Verified |
| Budget and information flow | One transaction authority, high-water label across two actual upstreams, no dispatch after invalid state or insufficient clearance, independent counters and restart proof. | Verified |
| Approvals and crash recovery | Exact one-use grant, workflow boundaries, no budget refund or redispatch, durable uncertainty and interruption coverage. | Verified |
| Evidence, replay and bounded analysis | Verify signed workflow history and legacy bundles, policy divergence and a reproducible finite information-flow counterexample. | Verified |
| Workstation | Live committed lifecycle, identity, usage and approvals. Authenticated CSRF-protected actions, stale handling and browser acceptance. | Verified |
| Release engineering | Reproducible optimized measurements, local gates, Windows and Ubuntu private package acceptance and exact-commit CI. | Verified |
| Delivery | Private main synchronized, no external distribution, owner record remains HOLD. | HOLD preserved |

Windows local checkpoint: 36 anchored workflow receipts, 11 baseline decisions, first divergence at 7, five-transition counterexample, and independent offline counts unchanged at vault 1 and writer 2. Storage migration, lifecycle race and reservation recovery regressions passed. See the [engineering handoff](docs/engineering/handoffs/WW-M7-01.md). Both verified private archives and the Windows benchmark are recorded in the handoff. [Exact implementation run](https://github.com/shikhar-sahay/writwell/actions/runs/50074577027) passed all twelve jobs on `ef0f51827ac1d19aa032e011e877c427d8ae6ab9`. The documentation-only closeout preserves those binary identities.

## WW-PREVIEW-03 acceptance matrix

| Area | Status and evidence |
| --- | --- |
| Reference identity | Both engineering archives verified against the previous authenticated CI run, digests and registry. Owner gate stays closed. |
| Clean evaluator journey | Windows and hosted Ubuntu corrected packages passed the literal installation, smoke, diagnostic and triage guide. Ubuntu verified interactive cleanup, and Windows also verified interactive cleanup in a separate local terminal. |
| Workstation and safety | Both hosted packaged Chromium cases passed on each platform. A complete local Windows tour passed with the fix for Chromium-blocked port 4045. [Exact implementation CI](https://github.com/shikhar-sahay/writwell/actions/runs/49880284317) passed 12 of 12 jobs at `764d2ca17bd7ff376c9006f703d82974c5577ab0`. This documentation closeout records separately verified package identities and does not produce replacement binaries. |
| Materials and decisions | Start, session, results, support, feedback, decision, runbook and friction register are linked from the preview index. |
| Distribution | HOLD, with exact authorization fields unchanged. |

[Rehearsal handoff](docs/engineering/handoffs/WW-PREVIEW-03.md) · [Owner decision](docs/release/preview/launch-decision.md)

## WW-PREVIEW-02 acceptance matrix

| Area | Disposition and evidence |
| --- | --- |
| Baseline and historical identity | Complete and verified. Authenticated private main and 12/12 WW-PREVIEW-01 jobs verified at f99e597. All four historical archives and manifest digests were rechecked without running packaged code. |
| Registry, archive bounds and trust | Complete and verified. Strict same-platform supersession and offline verification passed. Both hosted private archives were retrieved and verified against producer logs and external registry records. |
| Diagnostics and triage | Complete and verified. Bounded local reports, deterministic duplicate fingerprints, secret canaries and an actual synthetic issue draft passed. |
| Stabilization | Complete and verified. Four extracted runs per hosted platform passed with zero fixture timeouts. Release of the port and gateway lock, retained resume, partial diagnostics and guarded cleanup passed. |
| Exact implementation delivery | Complete and verified. The [private implementation run](https://github.com/shikhar-sahay/writwell/actions/runs/49827340997) passed all 12 required jobs for `dc5f16ef98437d2f08d112de2ab568b99ec32dca`. The documentation and evidence successor uses local checks. |
| Signed build attestation | Blocked by unavailable signing evidence. Private signing eligibility was not established. Checksum integrity and CI recording remain separate from provenance and authenticity. |
| Distribution | Owner decision pending. The owner authorization record remains HOLD. |

[Engineering handoff](docs/engineering/handoffs/WW-PREVIEW-02.md) records exact commands, verified artifacts, counts and commit history. [Commit-bound candidate records](docs/release/preview/ww-preview-02-verified.json) remain outside the archives they identify.

## WW-PREVIEW-01 acceptance matrix

Starting checkout c176234a7c06b4884528b58ab7943cddf224eb4d, clean and synchronized with authenticated private main. Rust 1.100.1, Python 3.13.5, Node 22.17.0 and pnpm 10.12.4 available. WW-RC-02 authorization remains on hold.

| Area | Acceptance |
| --- | --- |
| Package and doctor | Bind the extracted package to a verified archive and expected commit, check prerequisites, and diagnose unsupported or blocked states. |
| Synthetic workflow | Run the shipped fixture through real MCP policy, operator approval, durable recovery, evidence verification, replay and bounded analysis. |
| Reports and privacy | Export bounded JSON and Markdown from explicit fields, test canary exclusion, and keep feedback local. |
| Lifecycle | Verify fresh identities, runtime restart, bounded cancellation, and guarded cleanup of tracked fixtures. |
| Platform and delivery | Exercise a clean Windows package and Ubuntu hosted packaging and browser checks, preserve baseline gates and frozen artifact identities, and keep the owner gate closed. |

## WW-PREVIEW-01 implementation checkpoint

Local checkpoints 8c00f07, 84fea09 and f0026c4 added the package doctor, guarded disposable workspace, allowlisted reports and real synthetic MCP runner. The first external Windows extraction passed doctor and smoke. It verified 21 anchored receipts, matched nine authorization decisions, found first divergence at receipt 3 and reproduced a two-step counterexample. The independent upstream count stayed at three during offline analysis. Local Rust formatting, Clippy, locked build, all 77 tests, CLI help/version, frozen frontend install, formatting, lint, typecheck, all six Vitest tests and frontend build passed.

Two Windows engineering-package iterations passed, including retained offline resume, interruption by closed terminal input, real canary exclusion, and confirmed removal of disposable state. Source review identified a detached workstation risk after forced runner exit. The workstation now supports an opt-in stdin lifetime and the extracted acceptance test checks loopback release after killing its supervisor. The hosted implementation run at 24119ae passed Windows packaged acceptance and exposed an Ubuntu authentication I/O failure. The follow-up at 401d01a passed Ubuntu clean-package acceptance, including both repetitions, and its archive was verified independently on Windows. The Windows job at that checkpoint reported a logout I/O error while standalone Windows browser and MCP jobs passed. The smoke now posts a bodyless logout to match the native endpoint's empty-request contract. It still checks exact 204 and rejects the revoked cookie when it is presented on a new connection. Final delivery is validated by the authenticated exact-commit matrix. See the [preview handoff](docs/engineering/handoffs/WW-PREVIEW-01.md). The [preview handoff](docs/engineering/handoffs/WW-PREVIEW-01.md) records commands, limits and release decision. The [owner decision record](docs/release/preview/authorization.md) remains on hold.

## WW-RC-02 documentation closeout

The reviewed binary source is frozen at "40cd623695e8f3a7c3bb2cbad84549a7134fa4a9" using private CI run 49557027452. The documentation preparation commit and closeout successor carry the preview materials. The closeout uses GitHub's skip directive because the push workflow also builds and uploads new candidates. Local documentation validation and archive verification cover this delivery. The owner form defaults to Not authorized. No evaluator contact or distribution occurred, and the synthetic-only cohort is on hold. [Closeout handoff](docs/engineering/handoffs/WW-RC-02.md#ww-rc-02-documentation-closeout) · [Owner decision](docs/release/preview/authorization.md)

## WW-RC-02 private preview preparation

Authenticated main matched the reviewed candidate, the exact CI run passed 11 jobs, and both Windows and Ubuntu archives verified. Fresh Windows smoke, synthetic setup and discovery, the targeted packaged Chromium scenario, and the guided bundled-fixture check passed. Linux runtime results came from the exact artifact's hosted job. The documentation is ready for the owner's recipient, terms, trust and support decisions. The preview is at the authorization gate. [Readiness assessment](docs/release/preview/README.md) · [Handoff](docs/engineering/handoffs/WW-RC-02.md)

## WW-RC-01 verification and delivery

Recovered a clean private main at M6 commit 54f1ddb86583d5ca7a1e4b8d4a0c6577369a0eb9. Original hosted acceptance and both artifact wrappers, archives and manifests verified. Windows original extraction passed the CLI smoke, interactive setup and two packaged Chromium cases. Original Ubuntu package execution was corroborated by its hosted job.

The five missing dependency notices were corrected in 5f192634cbc2c4fbc8db249db0f6299534267ae6. The review ledger and owner decision materials were committed in dcdab37d9f2ed90ff1003fc36d548c76adaa5011. Both corrected artifacts from that checkpoint were independently verified and its eleven jobs passed. Native installation prerequisites were documented in 5beb41714fa842effe29b82e7565f7e8c9f77359. Fixture-only readiness fixes in b4c57222bf07a0ecf0d387ce6a68862b18793516 passed the full optimized benchmark and real MCP suite while preserving their assertions.

Local verification includes 77 Rust tests, 24 final real MCP cases, 20 defensive entries, six Vitest cases, two original packaged Chromium cases and three packaging regressions. Fresh RustSec, pnpm and Python version metadata had no listed findings. The two clean Windows builds matched assets and differed in native binary digest. The two original archives reproduced from their original compiled inputs. The optimized 12-sample rounds measured 14.06 and 16.86 ms added p50. Failed benchmark and MCP attempts are recorded in the handoff.

The closure commit contains local and checkpoint evidence. Verify the private Quality gates run and package identities against the selected reviewed binary commit whenever selecting distribution artifacts. A documentation revision may be newer than the binary source. The review provides an owner decision register. The next action requiring authorization is a decision about whether to use a private preview and which artifact trust policy and redistribution terms to apply. Public distribution remains pending. [Review index](docs/release/review/README.md) · [Handoff](docs/engineering/handoffs/WW-RC-01.md) · [Private workflow history](https://github.com/shikhar-sahay/writwell/actions/workflows/ci.yml?query=branch%3Amain)

## Archived M6 state

The following checkpoint preserves the previous session record. See the [M6 handoff](docs/engineering/handoffs/WW-M6-01.md) for recorded commands and delivery evidence.

## Delivered checkpoint

The M4 starting point was `a4e642cbe82c3fa2f89cdde5a7e61332eb6de7c1`. The authenticated browser workstation now serves all eight pages and uses the gateway owner for committed runtime state, exact approvals and signed evidence. The workstation process can run bounded artifact verification, replay and finite scenario analysis while the gateway is offline. It has no tool dispatch interface.

Local checks passed with 74 Rust tests, including six API cases, 24 real MCP subprocess tests, six Vitest cases and two Chromium scenarios. The browser workflow verified 18 signed receipts, matched seven baseline evaluations, found the first alternative divergence at receipt 3, reproduced a two-step violation and separately showed an inconclusive result at the state limit. The independent upstream count stayed at three during analysis.

The reviewed implementation `bb0fe4b3147e1752ae389ad249404466368b0814` passed all eight hosted jobs. Linux browser setup required pinning the hosted runner to Ubuntu 24.04 to keep the locked Chromium build. [Hosted acceptance](https://github.com/shikhar-sahay/writwell/actions/runs/47906025109) · [M5 handoff](docs/engineering/handoffs/WW-M5-01.md)

## M6 starting checkpoint

The assignment checkout matched private main at `d9a561a2a270a4393d7b17452b5791fa94055009` and started clean. Rust 1.100.1, Node 22.17.0 and pnpm 10.12.4 were present. The complete pre-change baseline passed with 74 Rust, 24 MCP, six Vitest, and two Chromium cases. Browser verification exported 18 receipts and preserved the independent upstream invocation count at three throughout offline analysis. The [M6 acceptance matrix](docs/engineering/m6-acceptance.md) records remediation policy and exit conditions. Public distribution, licensing, naming and deployment remain owner decisions.

## M6 continuation checkpoint

Local main recovered at `1731b2f`, one commit ahead of private main `d9a561a`. The index was unstaged. The existing production regression report has 18 cases with passing observations, plus two parent tests. The 12-sample benchmark smoke report remains at `target/m6/performance-smoke.json`. RustSec and pnpm advisory scans and the patched reports are in `target/m6/`.

Recovered unstaged work contains the serde_json and Zod security updates, a pinned Python SDK fixture, a benchmark runner, the candidate builder, a package demo and executable-relative workstation assets. No archives or hosted M6 runs existed at recovery. Subsequent Windows extraction verified nine receipts, three replay evaluations and upstream count 2 to 2. Chromium against the same extracted production build verified 18 receipts and upstream count 3 to 3. Python MCP 2.2.0 client and server passed on Windows, including explicit legacy rejection and a prohibited transfer before and after restart. The two 40-sample benchmark rounds are preserved at `target/m6/performance-2026-12-15.json`. Stage timings are at `target/m6/stages-2026-12-15.json`. Private candidate and advisory jobs now run on main. The initial hosted Windows and Linux candidate jobs reached packaging, then failed because offline Cargo metadata needed additional locked crates. The workflow now explicitly fetches the host dependency graph. The optimized post-update benchmark and focused evidence corpus passed. RustSec found no remaining advisory or yanked-package warning. The local parallel MCP run hit fixture deadline failures and a partial-write polling error, which is corrected in the harness. The serial MCP suite passed 24 of 24 and the defensive suite passed all 20 test entries. A fresh checkpoint binary passed the four-window process-kill case. Local Windows package acceptance passed and the Ubuntu package passed hosted extraction, browser tests and independent interoperability. The hosted Windows extraction and browser step passed as well. See the handoff and exact main run for delivery evidence.
