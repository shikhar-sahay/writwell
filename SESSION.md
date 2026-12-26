# Live session

| Field | Value |
| --- | --- |
| Task | WW-OWNER-01 product operability and owner readiness |
| Updated | 2026-12-26 |
| Branch | main |

## WW-OWNER-01 product operability and owner readiness

Fast-forwarded the clean checkout from `01a6bf45525acdefee141d62ed5500797becdff9` to `a7e4269e1d09c2613bd040343e30f0d50e561e07`. Local and authenticated public main matched before implementation. Release, package distribution and external evaluation remain HOLD. The M11 and WW-UI-01 archive identities remain frozen.

| Area | Evidence |
| --- | --- |
| Local operation | Windows launcher built the CLI and workstation, started a fresh fixture, reached HTTP readiness and removed the workspace on shutdown. Reuse starts from the existing build outputs. |
| Guided scenario | Windows smoke matched nine baseline decisions, verified 21 signed receipts, reproduced a two-step counterexample and held the upstream witness at three across offline analysis. The managed case confirmed workflow-scoped revocation with zero effects on the refused call and a real permitted operation in the unaffected scope. |
| Workstation and learning | Targeted first-run changes, [owner operating guide](docs/workstation.md#local-source-launcher) and [source walkthrough](docs/learning/owner-walkthrough.md). Owner hands-on review is pending. |
| Public source | [Artifact visibility](docs/release/preview/artifact-visibility.md) records historical exposure and the change to ephemeral packaging and browser runs without uploaded archives or traces. No project license has been declared. |
| Delivery | Exact implementation `84654e97e187339c07296332521f224e7c2c246f` passed all 12 [hosted jobs](https://github.com/shikhar-sahay/writwell/actions/runs/51922418528), with zero uploaded artifacts. The [handoff](docs/engineering/handoffs/WW-OWNER-01.md) and [candidate snapshot](docs/release/preview/ww-owner-01-engineering.json) record the Windows and Ubuntu package evidence. Owner hands-on acceptance is pending. |

The initial [hosted run](https://github.com/shikhar-sahay/writwell/actions/runs/51922085593) found a newly published advisory for the MCP integration fixture’s transitive Hono dependency. The integration workspace now pins the patched 4.13.26 release. Both local npm advisory checks returned zero findings.

## WW-UI-01 operator workstation redesign

Entry was clean private main at `c8ab5f46f02fe1c2fff515832b34804e16e30bdd`. The owner authorized the presentation, interaction and frontend testing exception. M11 runtime behavior and external HOLD stay in scope as constraints. See the [audit and handoff](docs/engineering/handoffs/WW-UI-01.md).

| Acceptance | Status |
| --- | --- |
| Source audit and baseline | Baseline six real Chromium scenarios passed. Local browser captures preserved separately. |
| Workstation design and interaction | Implemented all authenticated routes and pairing, keyboard launcher, responsive panes, and three appearance choices. |
| Local acceptance | Seven source and seven extracted Windows Chromium scenarios and four smoke runs passed locally on `81fb732664e52e6f2280a02739a559f2a5c00644`. The guided tour passed with three upstream calls before and after offline analysis. |
| Hosted stabilization | [Run 50875978978](https://github.com/shikhar-sahay/writwell/actions/runs/50875978978) exposed an example selection race and a crash fixture readiness timeout. Both paths have focused corrections. The delayed-response test reproduced the old browser race and passed after correction. The corrected commit `5b5b078ca21b37a34090541318177f0de82cde85` passed the local guided tour. [Replacement hosted matrix](https://github.com/shikhar-sahay/writwell/actions/runs/50879890803) |
| Hosted acceptance | All 12 jobs passed on `5b5b078ca21b37a34090541318177f0de82cde85`. Independently verified Windows and Ubuntu engineering archives are recorded in the [WW-UI-01 candidate registry](docs/release/preview/ww-ui-01-verified.json). |
| Distribution | Owner review only. Frozen M11 records and authorization HOLD remain unchanged. |

## WT-01 technical mastery

Entry was clean, synchronized private main at `4815b825e341a5a418739070785728f9846e2343`. M0–M11 engineering and WW-EVAL-01 preparation are complete. The initial release scope is frozen at `f661e41df739d17ca876fdd0ff0af87cea8ee1cb`. The prospective v0.1.0 requires separate owner approval. No M12 is planned.

WW-HOLD-01 preserved both exact reviewed native archives, hosted wrappers and verification and acceptance records in the owner-local `writwell-archive/WW-M11-01` directory outside the checkout. The archives were independently verified against the [candidate registry](docs/release/preview/ww-m11-01-verified.json) before and after copying. [Preparation handoff](docs/engineering/handoffs/WT-01.md)

The [learning programme](docs/learning/README.md) follows four owner-led study phases and reuses the existing isolated synthetic tooling. The owner's next action is to answer Session 1 questions. Practical execution and assessment are pending the owner's participation. External evaluation and distribution remain on HOLD. Release stabilization depends on actual evaluation findings.

## WW-EVAL-01 preparation

M0–M11 engineering is complete. The initial release scope is frozen at `f661e41df739d17ca876fdd0ff0af87cea8ee1cb`, accepted in all twelve hosted jobs. The documentation-only M11 baseline was `d0d82276742c990dd160db2a463c1018fa3c7f62`. Authenticated private main and its Git-advertised ref matched on entry, with a clean worktree.

The [M11 candidate registry](docs/release/preview/ww-m11-01-verified.json) binds Windows artifact 17349494753 and Ubuntu artifact 17349453190 to the exact reviewed archive and manifest digests. Both were available on December 20, 2026 and their retained bytes verified. The hosted expirations and decision checklist are in the [single owner package](docs/release/preview/m11-evaluation-decision.md). The existing evaluator guides now target M11 and include a bounded live tour, offline policy task, scorecard and diagnostic instructions. The rewritten Windows install, diagnosis and cleanup instructions passed a focused rehearsal on the exact extracted archive. A separate retained synthetic run verified 21 checkpoint-anchored receipts, matched nine baseline decisions, and produced all three independently prescribed policy dispositions with three upstream effects before and after analysis. Ubuntu execution evidence remains from the frozen source's hosted rehearsal. Preparation is internal. Independent evaluation has not occurred and external distribution remains HOLD.

The owner must select and authorize any cohort, scopes, platforms, channels, terms, dates, data handling, and support. Stabilization depends on concrete findings. The prospective v0.1.0 publication requires a separate owner decision.

## WW-M11-01 acceptance matrix

Recovered clean private main at `0f954ce11768ea8e83aed6c5c8c9510c7296a926`. Local HEAD, tracking ref, Git advertisement and authenticated GitHub branch matched. The exact [M10 implementation run](https://github.com/shikhar-sahay/writwell/actions/runs/50545220610) passed 12 jobs on `48c950c90aabd3456018aac5c086aeb464768fb2`. Historical artifacts are recorded in the [M10 registry](docs/release/preview/ww-m10-01-verified.json). Rust and Cargo 1.100.1, Node 22.17.0, pnpm 10.12.4 and Python 3.13.5 are available. The local Windows Docker daemon is unavailable. Container acceptance requires a hosted run.

| Area | Verification required | State |
| --- | --- | --- |
| Baseline and initial release scope | Reconcile source, authenticated hosted results, historical artifacts and owner decisions. Classify existing capabilities. | Baseline verified. [Initial scope](docs/release/initial-scope.md) recorded and frozen. |
| Operational visibility and diagnostics | Exercise typed local events, readiness, scoped observations and redacted support output with synthetic failures. | Verified locally. The focused journal fault reports one evidence failure, zero attempts and zero effects. |
| Configuration maintenance | Validate, preview, activate and roll back compatible revisions without changing pinned authority or durable state. | Verified locally for same-endpoint HTTPS changes and the exclusive owner. |
| Credential and TLS maintenance | Verify fail-closed rotation, generation invalidation, and recovery without redispatch. | Verified through the restart-only fixture, old credential and certificate rejection, rollback, and 37 anchored receipts. |
| Workstation | Inspect live operational status and connection diagnostics through the owner interface. Preserve scoped context access. | Six Windows Chromium cases passed, including real operational counters. Deployment selection remains offline owner CLI. |
| Demonstration and characterization | Record witnessed mixed transport effects, evidence, offline analysis, optimized latency and bounded reliability. | Nine optimized rounds and ten lifecycle rounds recovered and validated. [Raw results](docs/benchmarks/results.md#m11-windows-operational-measurements) |
| Native and container acceptance | Run Windows and Ubuntu package and hosted container gates. Independently verify private engineering artifacts. | Verified. All twelve exact hosted jobs passed and both private packages and their maintenance guides were independently checked. |
| Feature freeze and handoff | Reconcile verified scope and risks, document engineering artifacts and owner decisions, synchronize private main. | Initial feature scope frozen after exact acceptance. Distribution HOLD remains in effect. |

Checkpoint `32d73b93db1b506ad18c1d4499363f339cb05d50` implements bounded typed observations, owner status, redacted support projection, and offline HTTPS maintenance with signed selection. The focused Windows maintenance test verified 37 checkpoint-anchored receipts and four baseline decisions. The independent effects stayed at two through offline analysis. The first TLS test classified a wrapped certificate error as generic transport loss. Matching the typed rustls cause through the I/O wrapper fixed the classification and the test passed. Windows Chromium passed all six real workstation cases and 37 Python tooling tests passed. The existing Clippy gate passed with warnings denied.

Continuation recovered main and origin/main at 797dc9a697b3f414f89c07a25b88a102fa5a69fa with no staged changes and only closeout documentation in the worktree. The exact authenticated run 50550432032 passed all 12 jobs. The optimized raw result contains nine completed rounds with 108 measurements per pairing. The reliability result contains ten complete iterations with intact effect witnesses. Both hosted archives were downloaded and matched their authenticated wrapper SHA-256 digests. The archive inventory showed that the standalone maintenance guide was missing. The packaging correction `d615aed273a78917281b752a5118bfc12fb15a5e` adds the guide and checks for it on extraction. The focused populated database reuse test confirmed schema v5, the same signing key, a retained 23-receipt prefix, a 26-receipt new head and two independent effects. Final implementation `f661e41df739d17ca876fdd0ff0af87cea8ee1cb` also restores the typed evidence-persistence category without changing the transaction. The focused live fault test and all 30 storage tests passed. [Final hosted run](https://github.com/shikhar-sahay/writwell/actions/runs/50585242260) passed all twelve required jobs. Both [final archives](docs/release/preview/ww-m11-01-verified.json) were independently verified. The [initial feature scope](docs/release/initial-scope.md) is frozen and the [owner evaluation decision](docs/release/preview/m11-evaluation-decision.md) remains HOLD. The documentation-only closeout records this accepted source without a new hosted build.

## WW-M10-01 acceptance matrix

Started at clean private main `04b481efa933ee81768d1d379cd3eb8162320374`, tracking 0/0. Git advertisement and authenticated branch API agreed. The authenticated [M9 run](https://github.com/shikhar-sahay/writwell/actions/runs/50377155991) passed 12 of 12 jobs on `e5bcd57f47ecc2a4096a10d7467f46af550afab8`. Existing Windows toolchain is Cargo 1.100.1, Node 22.17.0 and pnpm 10.12.4. The Docker client is present and the local Linux daemon named pipe was unavailable. Use hosted container acceptance if the local daemon remains unavailable.

| Area | Verification required | State |
| --- | --- | --- |
| Design and M9 baseline | Bind transport adapters to one gateway and durable attempt path. Confirm protocol, exact M9 CI and owner boundary. | Design recorded |
| HTTP upstream | Explicit destination, TLS, separate credentials, per-generation inventory, strict JSON/SSE and no retry. | Verified. All four pairings and the TLS trust failure and success controls passed. |
| HTTP ingress | Modern MCP headers and fresh per-request context authentication, bounded requests, separate operator interface. | Verified. Per-request context authorization, transport header validation and restart passed. |
| Durable security and evidence | Generation checks, revocation, shared budget, clearance, interruption and restart, historical compatibility and anchored verification. | Verified. 55 TypeScript and 56 Python anchored receipts in separate trials. Actual M9 Windows coverage grew from 23 to 26 receipts with the same key and SQLite v5. |
| Offline policy analysis | Transport-aware baseline and hypothetical replay, finite counterexample and insufficient bounds. | Verified. All four transport pairs passed. Model explored 811 states and 5,348 transitions and reproduced the five-step stale-generation counterexample. One-state bound returned inconclusive. |
| Operations | Native and container readiness, persistence and shutdown, scoped workstation observations. | Verified. Native and container readiness, restart, listener release and mixed-transport Chromium passed. |
| Interoperability and delivery | Independent mixed transports, witnesses, benchmarks, reliability, native packages, container, final hosted CI and private candidates. | Verified on the exact implementation. |
| Owner authorization | Preserve HOLD and historical artifact registry. | In effect |

The shared upstream exchange, native HTTP listener and dual stdio plus HTTP mode are implemented. Strict workspace Clippy and 101 locked Rust tests passed on Windows. Native acceptance now covers independent TypeScript and Python MCP, endpoint certificate identity, response loss, durable revocation and historical evidence. Five optimized Windows mixed-transport runs passed. The first package verification exposed an incompatible scope declaration. The verifier now recognizes both historical stdio and an explicit HTTP scope requiring the three deployment files. Its 36 Python tests and checks of both historical and M10 archives passed. The intermediate implementation was `92980e570a272012007662333f7e758f8034f95f`. [Exact hosted run](https://github.com/shikhar-sahay/writwell/actions/runs/50519178662) was superseded by the readiness fix. The previous run at `6dcd78efcf0eaa0dcb0d180e0724a86c774d1fe7` passed the Ubuntu extracted package and container checks before failing the independent Python branch because `realpath` followed the environment interpreter symlink. The CI-only correction keeps the venv path and uses a native absolute path on Windows. No recipient contact or distribution occurred.

Windows full source acceptance passed 52 MCP/defensive test entries and six Chromium cases. The corrected locally built archive verified, ran the installed smoke and mixed HTTP suite and passed the packaged mixed-transport Chromium case. A second extraction outside the repository passed four packaged preview iterations with zero failures or fixture timeouts and the mixed transport smoke. HTTP-only readiness separately rejected a second owner, released the port and restarted with one preserved effect. Local Windows archive SHA-256 `a67b5ec0a49e415c6e1d4a9869dab926161bc22ac230262814f959d99d0a2ece` identifies the local build only. Six frontend tests and 36 Python tooling tests passed. Local M9 migration and independent Python HTTP tests passed. [Windows measurements](docs/benchmarks/results.md#m10-windows-mixed-transport-campaign)

### Final acceptance continuation

Recovered private main and its tracking ref at `92980e570a272012007662333f7e758f8034f95f` with an empty index. Retained the unfinished handoff and three raw benchmark reports. [Run 50519178662](https://github.com/shikhar-sahay/writwell/actions/runs/50519178662) completed with eleven successful jobs. Both package jobs, Ubuntu container execution and independent Python HTTP completed. The Windows MCP job passed 31 cases and failed the mixed-transport restart because it treated a partial stderr prefix as a complete listener announcement.

The correction waits for the complete loopback URL and terminating newline in the HTTP, migration and Chromium fixtures. A regression supplies the prefix, partial URL, URL completion and CRLF separately. Runtime code, authorization assertions, deadlines and the Python environment fix stay unchanged. The readiness correction `48c950c90aabd3456018aac5c086aeb464768fb2` passed the focused Windows HTTP and Chromium runs and was pushed to private main. [Replacement hosted run](https://github.com/shikhar-sahay/writwell/actions/runs/50545220610) passed all twelve jobs. Both final archives and the Ubuntu container identity were independently checked against the exact source.

Final implementation and package source `48c950c90aabd3456018aac5c086aeb464768fb2`. The documentation-only successor records the [handoff](docs/engineering/handoffs/WW-M10-01.md) and [verified engineering registry](docs/release/preview/ww-m10-01-verified.json). Hosted CI applies to the implementation commit. The owner record remains HOLD.

See the [Streamable HTTP specification](docs/specifications/streamable-http.md).

## Repository and documentation polish

The documentation pass starts from 59d2fa2bca248c4b76f1b3f54e50ee31a72877bd. Authenticated private main matched the clean baseline and the [M9 implementation run](https://github.com/shikhar-sahay/writwell/actions/runs/50377155991) passed all twelve jobs. The README now leads with the product, a gateway diagram, and a focused synthetic quick start. The documentation index is organized around reader tasks and links to the preserved engineering history. The owner record remains HOLD.

Local verification covered required documentation and link targets, the sample contract, CLI usage, and the focused Node 24.23.0 demonstration using the existing M9 build. The demo verified 20 receipts with no change to the upstream invocation count during offline analysis. This is a documentation-only closeout.

## WW-M9-01 acceptance matrix

Local HEAD, tracking ref and authenticated private main were clean and aligned at `53d201c5c3c929995649280237971c2d4e9d75bc`. The [baseline run](https://github.com/shikhar-sahay/writwell/actions/runs/50315502074) passed twelve jobs on `2b9ee338e41d2407b3e531d9d6ab0002c8b04c45`. Rust 1.100.1, Node 22.17.0 and pnpm 10.12.4 are available. M8 demonstrates one session and one optional workflow beneath SQLite schema version 4. Historical artifacts and the HOLD record are unchanged.

### Recovery checkpoint

Recovered local main at `2298b29`, three commits ahead of tracking and authenticated private main. The Git-advertised remote ref and authenticated branch API both returned `53d201c5c3c929995649280237971c2d4e9d75bc`. No M9 implementation had been pushed. The index was empty. Workstation, browser, synthetic fixture and private CI changes were present in the worktree.

Local checkpoints `f050253`, `75a46bc` and `2298b29` contain the authority design, durable owner and executable checks, and the offline analysis. The locked Rust gate passed before the checker addition. Strict Clippy and both new bounded checker tests passed. The recovered Windows subprocess invocation passed with 56 anchored receipts, ten matching baseline decisions, first comparison divergence at receipt 40 and independent counts of 1, 2 and 1. The finite comparison found and reproduced a three-step grant-scope counterexample, expanded the restrictive model to 128 reached states and 693 attempted transitions, and returned inconclusive at a one-state bound. The frontend type check, lint, six tests and build passed. The first scoped Chromium attempt failed before login during vault subprocess shutdown.

| Acceptance area | Final status and evidence |
| --- | --- |
| Contexts, budgets and confidentiality | Verified. Three real upstreams and three independently provisioned sessions used one owner. Shared-cap contention, workflow replacement, cross-session clearance and durable termination passed. |
| Principals, grants and workstation | Verified. Owner, reviewer and auditor Chromium roles, browser identity pin, scoped decisions, stale revisions, exact-approval resubmission and targeted revocation passed. |
| Runtime trust and compatibility | Verified. Admission and launch pin failures, unaffected route availability, genuine v4 migration and preserved 36-receipt M8 evidence passed. |
| Recovery and evidence | Verified. Five dispatch cuts, four administrative cuts and two receipt failure injections preserved committed state, charges, observed outcomes and checkpoint coverage. |
| Replay and bounded analysis | Verified. 56 anchored receipts, ten original evaluations and divergence at 40. The two-policy follow-up matched twelve decisions. The model reproduced a three-step counterexample and reported resource exhaustion explicitly. |
| Reliability and benchmarks | Verified. Three optimized Windows M9 runs with six passing cases. Exact-source raw CLI and isolated stage measurements are archived. |
| Delivery | Verified. The [exact implementation run](https://github.com/shikhar-sahay/writwell/actions/runs/50377155991) passed 12 jobs on e5bcd57f47ecc2a4096a10d7467f46af550afab8. Both private archives were independently verified. The documentation-only successor records those identities with skip CI. |
| Owner boundary | HOLD. Engineering artifacts only. No recipient contact or distribution. |

[Engineering handoff](docs/engineering/handoffs/WW-M9-01.md) · [Verified registry](docs/release/preview/ww-m9-01-verified.json) · [Benchmarks](docs/benchmarks/results.md#m9-windows-multi-context-authorization)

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

Final implementation `2b9ee338e41d2407b3e531d9d6ab0002c8b04c45` passed the [exact hosted run](https://github.com/shikhar-sahay/writwell/actions/runs/50315502074). The separately validated documentation successor preserves candidate identities. [Engineering handoff](docs/engineering/handoffs/WW-M8-01.md) Â· [Verified registry](docs/release/preview/ww-m8-01-verified.json) Â· [Benchmark results](docs/benchmarks/results.md#m8-managed-configuration-on-windows)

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

[Rehearsal handoff](docs/engineering/handoffs/WW-PREVIEW-03.md) Â· [Owner decision](docs/release/preview/launch-decision.md)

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

The reviewed binary source is frozen at "40cd623695e8f3a7c3bb2cbad84549a7134fa4a9" using private CI run 49557027452. The documentation preparation commit and closeout successor carry the preview materials. The closeout uses GitHub's skip directive because the push workflow also builds and uploads new candidates. Local documentation validation and archive verification cover this delivery. The owner form defaults to Not authorized. No evaluator contact or distribution occurred, and the synthetic-only cohort is on hold. [Closeout handoff](docs/engineering/handoffs/WW-RC-02.md#ww-rc-02-documentation-closeout) Â· [Owner decision](docs/release/preview/authorization.md)

## WW-RC-02 private preview preparation

Authenticated main matched the reviewed candidate, the exact CI run passed 11 jobs, and both Windows and Ubuntu archives verified. Fresh Windows smoke, synthetic setup and discovery, the targeted packaged Chromium scenario, and the guided bundled-fixture check passed. Linux runtime results came from the exact artifact's hosted job. The documentation is ready for the owner's recipient, terms, trust and support decisions. The preview is at the authorization gate. [Readiness assessment](docs/release/preview/README.md) Â· [Handoff](docs/engineering/handoffs/WW-RC-02.md)

## WW-RC-01 verification and delivery

Recovered a clean private main at M6 commit 54f1ddb86583d5ca7a1e4b8d4a0c6577369a0eb9. Original hosted acceptance and both artifact wrappers, archives and manifests verified. Windows original extraction passed the CLI smoke, interactive setup and two packaged Chromium cases. Original Ubuntu package execution was corroborated by its hosted job.

The five missing dependency notices were corrected in 5f192634cbc2c4fbc8db249db0f6299534267ae6. The review ledger and owner decision materials were committed in dcdab37d9f2ed90ff1003fc36d548c76adaa5011. Both corrected artifacts from that checkpoint were independently verified and its eleven jobs passed. Native installation prerequisites were documented in 5beb41714fa842effe29b82e7565f7e8c9f77359. Fixture-only readiness fixes in b4c57222bf07a0ecf0d387ce6a68862b18793516 passed the full optimized benchmark and real MCP suite while preserving their assertions.

Local verification includes 77 Rust tests, 24 final real MCP cases, 20 defensive entries, six Vitest cases, two original packaged Chromium cases and three packaging regressions. Fresh RustSec, pnpm and Python version metadata had no listed findings. The two clean Windows builds matched assets and differed in native binary digest. The two original archives reproduced from their original compiled inputs. The optimized 12-sample rounds measured 14.06 and 16.86 ms added p50. Failed benchmark and MCP attempts are recorded in the handoff.

The closure commit contains local and checkpoint evidence. Verify the private Quality gates run and package identities against the selected reviewed binary commit whenever selecting distribution artifacts. A documentation revision may be newer than the binary source. The review provides an owner decision register. The next action requiring authorization is a decision about whether to use a private preview and which artifact trust policy and redistribution terms to apply. Public distribution remains pending. [Review index](docs/release/review/README.md) Â· [Handoff](docs/engineering/handoffs/WW-RC-01.md) Â· [Private workflow history](https://github.com/shikhar-sahay/writwell/actions/workflows/ci.yml?query=branch%3Amain)

## Archived M6 state

The following checkpoint preserves the previous session record. See the [M6 handoff](docs/engineering/handoffs/WW-M6-01.md) for recorded commands and delivery evidence.

## Delivered checkpoint

The M4 starting point was `a4e642cbe82c3fa2f89cdde5a7e61332eb6de7c1`. The authenticated browser workstation now serves all eight pages and uses the gateway owner for committed runtime state, exact approvals and signed evidence. The workstation process can run bounded artifact verification, replay and finite scenario analysis while the gateway is offline. It has no tool dispatch interface.

Local checks passed with 74 Rust tests, including six API cases, 24 real MCP subprocess tests, six Vitest cases and two Chromium scenarios. The browser workflow verified 18 signed receipts, matched seven baseline evaluations, found the first alternative divergence at receipt 3, reproduced a two-step violation and separately showed an inconclusive result at the state limit. The independent upstream count stayed at three during analysis.

The reviewed implementation `bb0fe4b3147e1752ae389ad249404466368b0814` passed all eight hosted jobs. Linux browser setup required pinning the hosted runner to Ubuntu 24.04 to keep the locked Chromium build. [Hosted acceptance](https://github.com/shikhar-sahay/writwell/actions/runs/47906025109) Â· [M5 handoff](docs/engineering/handoffs/WW-M5-01.md)

## M6 starting checkpoint

The assignment checkout matched private main at `d9a561a2a270a4393d7b17452b5791fa94055009` and started clean. Rust 1.100.1, Node 22.17.0 and pnpm 10.12.4 were present. The complete pre-change baseline passed with 74 Rust, 24 MCP, six Vitest, and two Chromium cases. Browser verification exported 18 receipts and preserved the independent upstream invocation count at three throughout offline analysis. The [M6 acceptance matrix](docs/engineering/m6-acceptance.md) records remediation policy and exit conditions. Public distribution, licensing, naming and deployment remain owner decisions.

## M6 continuation checkpoint

Local main recovered at `1731b2f`, one commit ahead of private main `d9a561a`. The index was unstaged. The existing production regression report has 18 cases with passing observations, plus two parent tests. The 12-sample benchmark smoke report remains at `target/m6/performance-smoke.json`. RustSec and pnpm advisory scans and the patched reports are in `target/m6/`.

Recovered unstaged work contains the serde_json and Zod security updates, a pinned Python SDK fixture, a benchmark runner, the candidate builder, a package demo and executable-relative workstation assets. No archives or hosted M6 runs existed at recovery. Subsequent Windows extraction verified nine receipts, three replay evaluations and upstream count 2 to 2. Chromium against the same extracted production build verified 18 receipts and upstream count 3 to 3. Python MCP 2.2.0 client and server passed on Windows, including explicit legacy rejection and a prohibited transfer before and after restart. The two 40-sample benchmark rounds are preserved at `target/m6/performance-2026-12-15.json`. Stage timings are at `target/m6/stages-2026-12-15.json`. Private candidate and advisory jobs now run on main. The initial hosted Windows and Linux candidate jobs reached packaging, then failed because offline Cargo metadata needed additional locked crates. The workflow now explicitly fetches the host dependency graph. The optimized post-update benchmark and focused evidence corpus passed. RustSec found no remaining advisory or yanked-package warning. The local parallel MCP run hit fixture deadline failures and a partial-write polling error, which is corrected in the harness. The serial MCP suite passed 24 of 24 and the defensive suite passed all 20 test entries. A fresh checkpoint binary passed the four-window process-kill case. Local Windows package acceptance passed and the Ubuntu package passed hosted extraction, browser tests and independent interoperability. The hosted Windows extraction and browser step passed as well. See the handoff and exact main run for delivery evidence.
