# WW-RC-01 engineering handoff

## Scope and recovered baseline

Internal release assurance on December 15, 2026 IST. The existing Windows assignment checkout was clean on private main at `54f1ddb86583d5ca7a1e4b8d4a0c6577369a0eb9`, ahead/behind 0/0. Authenticated Git and the GitHub API confirmed the baseline and private repository. The managed shell required supported escalation for checkout updates and network access. The GitHub CLI was absent, so authenticated evidence was obtained via the configured Git credential helper and the official REST API without emitting credentials. [M6 baseline workflow](https://github.com/shikhar-sahay/writwell/actions/runs/49503360016)

## Verified evidence and correction

- Both original artifact wrappers and inner archives matched the recorded SHA-256. Independent archive inventory verified the native target, every manifest entry and each committed source lockfile digest. Windows clean installation and packaged Chromium both passed. The Ubuntu producing job’s log shows the extracted Linux package ran the standalone, browser and defensive workflows. Local WSL returned access denied.
- The original Windows demo verified nine signed receipts, three baseline evaluations and a depth-two counterexample with upstream count 2 to 2. The original packaged browser verified 18 receipts, seven baseline decisions, divergence at receipt 3 and a reproducible two-step counterexample. The gateway recovered an interrupted real effect as unknown. Offline analysis left the upstream count at 3. The browser also tested wrong trust, missing checkpoint coverage and the commitments-only path.
- Original packages lacked five Cargo notices. Commit `5f192634cbc2c4fbc8db249db0f6299534267ae6` collects the two yaml-rust2 notice files and bundles pinned upstream license copies for the four other crate versions. It refuses missing notices and adds three focused regressions. The corrected Windows development archive passed verification and its standalone demo from a fresh extraction. Both corrected checkpoint artifacts verified and all eleven jobs passed. [Corrected hosted checkpoint](https://github.com/shikhar-sahay/writwell/actions/runs/49552661828) · [Package report](../../release/review/corrected-checkpoint-artifacts.json)
- Fresh advisory checks used cargo-audit 0.23.0, RustSec snapshot `e38d1f9528843c0beafa140dfd9f646e74728dec`, and pnpm 10.12.4. Rust reported zero vulnerabilities and warnings across 157 entries. pnpm reported zero advisories across 81 frontend and 28 integration entries. All 29 pinned Python test versions returned available PyPI metadata with no listed vulnerability and no fully yanked version.
- Two benchmark attempts missed the fixture’s 900 ms startup catalog deadline and produced no raw report. The test-only correction restored the deliberate timeout workflow. The rerun used the original optimized package to collect two 12-sample rounds plus five warmups each. Direct p50 was 11.10 and 9.19 ms. Mediated p50 was 25.16 and 26.05 ms. Added p50 was 14.06 and 16.86 ms. Raw M6 measurements were preserved and recalculated. [Benchmark review](../../release/review/benchmark-review.md)
- Deployment claims now explain the actual reserve/attempt/permit sequence, supported installation, replay and checkpoint trust, and the local browser boundary. Package attestations were unavailable to the review under the observed private repository access. [Evidence ledger](../../release/review/evidence-ledger.md) · [Artifact assurance](../../release/review/artifact-assurance.md) · [Benchmarks](../../release/review/benchmark-review.md)

- Native binary inspection confirmed the undisclosed Visual C++ and glibc prerequisites, now documented in the install guide. The original unpacked Windows CLI validated the packaged sample contract and the interactive setup produced a configuration that passed gateway validation and live discovery.
- Both isolated clean Windows builds matched all browser asset bytes and differed in executable digest. PE timestamps and CodeView IDs differed. Both original archives rebuilt exactly from identical original compiled inputs. [Reproducibility](../../release/review/reproducibility.md)

## Verification commands

- `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings`, `cargo build --locked --workspace`, and `cargo test --locked --workspace --all-features`.
- `cargo run -p writwell-cli --locked -- --help`, `cargo run -p writwell-cli --locked -- --version`, and `cargo build --locked -p writwell-runtime --example m3_checkpoint --features test-checkpoints`.
- `pnpm.cmd --dir frontend install --frozen-lockfile`, then `format:check`, `lint`, `typecheck`, `test` and `build` in the same frontend workspace.
- `pnpm.cmd --dir integration/mcp install --frozen-lockfile`, `npm.cmd exec --yes --package=node@24.23.0 -- node --test --test-concurrency=1 integration/mcp/demo.test.mjs`, and `node --test integration/mcp/adversarial.test.mjs`.
- `python -m unittest discover -s scripts -p 'test_candidate.py'`; `python scripts/candidate.py verify <archive> --commit <baseline-sha> --sha256 <trusted-sha256> --extract <fresh-parent>`; `python examples/demo.py --smoke` in the extracted package; and `pnpm.cmd --dir integration/mcp test:browser` with `WRITWELL_BINARY` pointing to the extracted CLI and `WRITWELL_PACKAGED_ACCEPTANCE=1`.
- `cargo-audit audit --db <fresh-advisory-db> --no-fetch --json`, `pnpm.cmd --dir frontend audit --json`, `pnpm.cmd --dir integration/mcp audit --json`, and the PyPI JSON release queries.
- `node scripts/check-docs.mjs`, `git diff --check` and `git diff --cached --check`.

## Observed gate results

| Area | Result |
| --- | --- |
| Rust gates | Format, Clippy with denied warnings, locked build, 77 tests, help and version passed. Zero Rust tests failed, were ignored or were filtered |
| Frontend | Frozen installation, format, lint, type checks, Vitest (6/6) and production build passed |
| MCP and recovery | Initial local run ended 8/24 after fourteen startup timeouts, one shutdown rejection and one missed observation deadline alongside recompilation. A quiet rerun passed 22/24 with two catalog timeouts. Test-only discovery deadlines were corrected in b4c57222bf07a0ecf0d387ce6a68862b18793516. The final local pinned rerun passed 24/24 with zero skips or failures. No production settings or security assertions changed |
| Production acceptance | The explicit local process-kill run covered all four checkpoints. The MCP evidence case verified 20 receipts, first alternative divergence at receipt 3, two-step counterexample and upstream count 4 before and after offline analysis. The defensive run passed 18 cases plus two parent entries. The original Windows packaged Chromium passed both cases |
| Corrected package acceptance | The notice regression passed 3/3 locally and on both hosted candidate jobs. Both extracted checkpoint archives verified, including each notice path, and both held 2→2 independent upstream calls in the smoke and 3→3 in packaged browser analysis. Local Linux execution was unavailable. Hosted Linux logs establish its actual acceptance |
| Documentation and Git | Link validation and staged diff hygiene passed. All dependency lockfiles and production runtime sources were unchanged. The verified checkpoint CI is linked above |

For the successful optimized benchmark, set WRITWELL_BINARY to the original extracted Windows executable, WRITWELL_BENCH_REPORT to a fresh report path, WRITWELL_BENCH_SAMPLES to 12 and WRITWELL_BENCH_ROUNDS to 2, then run `node --test integration/mcp/benchmark.mjs`. The exact final commit’s hosted acceptance follows the closure commit and is independently verifiable in the workflow history. Check the run’s head SHA rather than using the latest green run generally.

## Commit map

- `5f19263` Include upstream notices and regression tests.
- `dcdab37` Record evidence, claims and owner decision materials.
- `5beb417` Document measured native installation prerequisites.
- `b4c5722` Give fixture startup adequate time without changing its assertions.
- The closing documentation commit records these measured results and the remaining owner decisions.

## Owner transition

[Review index](../../release/review/README.md) · [Readiness scorecard](../../release/review/final-verdict.md) · [Owner register](../../release/review/owner-decisions.md) · [Quality gates on main](https://github.com/shikhar-sahay/writwell/actions/workflows/ci.yml?query=branch%3Amain)

The next decision is whether to authorize a scoped private preview of the verified corrected candidate after reviewing redistribution terms and trust. Public release still requires owner approval of the name, project licensing, disclosure policy, provenance, exact assets and publication scope. No owner decisions were made by this assignment.
