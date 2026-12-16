# WW-PREVIEW-01 engineering handoff

## Baseline and distribution

Started from the authenticated, synchronized WW-RC-02 closeout `c176234a7c06b4884528b58ab7943cddf224eb4d`. The separate frozen binary source remains `40cd623695e8f3a7c3bb2cbad84549a7134fa4a9`. The inner archives were rehashed locally and matched the retained [release evidence](../../release/review/artifact-assurance.md).

| Frozen archive | SHA-256 |
| --- | --- |
| Windows ZIP | `b306978f885eb03ac2faac1e4960c7b217ec4de32abc97faf80035f6f4976d7b` |
| Ubuntu tar.gz | `02e7f77d8f7c6ae955f3d2a72cb01dd26321742d7e29c5c4c4534081c037577e` |

The private [baseline run](https://github.com/shikhar-sahay/writwell/actions/runs/49557027452) recorded 11 successful jobs on the reviewed binary source. New engineering builds have separate commit-qualified identities. No preview recipient was contacted and no artifact was distributed. The original [owner authorization record](../../release/preview/authorization.md) remains unchanged and the cohort stays on hold.

## Design

The package adds standard-library Python commands at `examples/preview.py`. The [Toolkit guide](../../release/preview/toolkit.md) also ships as `examples/preview-guide.md`. The doctor authenticates file identity against supplied exact archive bytes and expected source commit, verifies native support and exercises real gateway discovery in temporary state. SHA-256 depends on a separately trusted digest and does not establish independently signed provenance. Verify the archive before loading the bundled scripts.

The runner reuses the packaged synthetic MCP fixture and invokes the native compiler, SQLite store, gateway, authenticated operator service, signer, evidence verifier, replay evaluator and bounded checker. The fixture has an explicit delayed response after a confirmed local effect so the runner can stop the synthetic gateway deterministically. The restarted gateway classifies the recorded execution as unknown. Counts come from a separate fixture file. Offline commands cannot open a configured upstream. The counterexample is explored by the bounded checker and reproduced with its normal CLI.

The runner owns random temporary roots and uses exact run names, ownership markers, file identity, runner and database locks, file type checks and bounded no-follow traversal for disposal. Manual deletion requires a typed confirmation on a terminal. A local user with control of their own account, package, interpreter or temp directory can tamper with the test environment. The preview workspace is not a host sandbox. The preview workstation uses the opt-in native stdin lifetime. A forced runner exit closes the local pipe, allowing the workstation to shut down and release its port. A stopped process can leave local files for manual diagnosis. Resume is offline evidence inspection only.

Reports export a fixed set of schema-checked names, counts, flags and status values. They exclude raw process output. Operators should keep stdout and report files for review and treat the interactive diagnostic stream, retained databases, traces and credentials as local only. CI tests a synthetic canary written by the real upstream as well as the interactive bootstrap code. No external reporting endpoint is configured.

## Observed Windows checkpoint

The first clean Windows extraction was `f0026c4a62e3aa53d464e7aadb10e18444b4f9a1`, archive SHA-256 `64b561e59dc5812b0734af99c5480f6b1abc729160333070b40e0394de346119`. Doctor and smoke exited successfully from an unrelated working directory. This is a development checkpoint.

| Check | Actual observation |
| --- | --- |
| Denial and confidentiality | Both denied while the upstream count remained 1 |
| Approval and exact resubmission | Count increased from 1 to 2 only after the exact request |
| Restart and recovery | Budget persisted, one interruption recovered as unknown, no redispatch, third dispatch consumed the final budget |
| Evidence | 21 anchored receipts, 17 in the earlier prefix, wrong key and modified signature rejected |
| Replay | 9 baseline decisions matched, divergence at receipt 3 in sequential comparison, recorded facts preserved, continuation labeled hypothetical |
| Bounded checker | Restrictive case covered 243 states and 972 transitions within its bounds. The discovered two-step case covered 2 states and 7 transitions and reproduced. A one-state bound returned inconclusive |
| Offline isolation | Upstream count 3 before and 3 after |

The Windows package at `c1199a8490fca8a99d0e7af816cd04891d6ee84d` had SHA-256 `8ef23088aa9155c76970ffe2f0a5ddb691f1dabda58e7a4348a0ded6d694be7c`. Its updated acceptance harness passed two real smoke runs with different signer fingerprints, retained-evidence resume, cleanup refusal without confirmation, interruption and cleanup on closed input, and port release after forced runner exit. The first port probe used a subsecond connection timeout and could not distinguish Windows TCP retry from a refusal. The bounded refusal probe now waits for the explicit result. Existing packaged Chromium acceptance passed both cases on the preceding `1e4cfea` package and independently observed 18 receipts with upstream count 3 to 3.

The first hosted Ubuntu package passed native extraction and the original smoke, then reported an I/O error during preview workstation authentication. The follow-up isolates each authenticated HTTP phase on its own connection, without retrying mutations. It also tolerates a disappearing file during live size accounting while leaving cleanup checks strict. The report distinguishes bootstrap, authenticated reads and logout connection failures. Exact hosted acceptance must cover the follow-up.

## Verification entry points

- `python -m unittest discover -s scripts -p 'test_*.py'` checks fixture ownership, cleanup, strict package inputs, error reporting, redaction and package regressions.
- `python scripts/test_packaged_preview.py INSTALL ARCHIVE COMMIT SHA256` executes setup, a refused unconfirmed cleanup, two smoke iterations, retained offline resume, closed-input interruption and canary checks outside the source checkout.
- The private Quality gates workflow retains all Rust, browser, MCP, packaging, frontend and documentation gates and applies the new extracted-package test on both producer platforms. Use the exact engineering commit and independently verify archive hashes at any future handoff.

The owner must still approve the intended artifact, recipients, exact scope, redistribution and naming terms, checksum and delivery paths, provenance limitation, contacts, dates, retention and redacted feedback terms before any external use.

## Acceptance evidence

The authenticated [implementation workflow](https://github.com/shikhar-sahay/writwell/actions/runs/49723716444) tested `401d01af778ffb48d5a155af735c62aece44a83d`. The Ubuntu 24.04 package job passed clean extraction, two smoke runs, offline resume, closed-input interruption, forced-exit port release, Chromium, 20 defensive test entries and independent Python MCP interoperability. The Ubuntu execution evidence is hosted. The private wrapper and inner archive were downloaded on Windows and independently verified without executing the Ubuntu binary. The local Windows runs used a Python-verified extraction and PowerShell `Expand-Archive` into a Unicode path. The standalone operator browser tour passed with actual browser approval, unknown recovery, evidence, replay, counterexample reproduction and sign-out. The two packaged Chromium tests are also part of the hosted matrix.

| Engineering checkpoint package | SHA-256 |
| --- | --- |
| Locally built Windows ZIP, `401d01a` | `38292cd04b3674e322577171b3b0f6968b6d48c8d61db382a503d9c9437f7e26` |
| Hosted Ubuntu tar.gz, `401d01a`, private artifact 16965562441 | `f2842bac0c4f7798a34b6ee31ba3fe8f8947405dc6dd44421b1530d5be3fd78c` |

The recorded Ubuntu results agreed with the Windows checkpoint in the table above, including 21 anchored receipts, nine replay comparisons, first divergence at 3 and upstream counts 3 to 3. Both platforms ran two disposable smoke iterations with independent signing identities and checked redaction, cleanup and interruption. A separately retained Windows report was generated with ordinary automatic cleanup. Opening the tour's temporary diagnostic stream as a pipe requires correct terminal encoding if scripting around its Unicode paths. The reports use portable JSON.

An initial local defensive run under competing Windows test processes failed 4 of its 20 test entries. The quiet serial rerun passed all 20, followed by 24 of 24 real MCP subprocess cases, with zero skipped. Initial exploratory browser driver attempts used ambiguous or incorrect test selectors. The corrected driver exercised the same product workflow successfully without changing the UI. Local Windows Rust verification recorded 77 passed and zero ignored, frontend recorded six passed, and Python recorded 14 passed.

```text
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo build --locked --workspace
cargo test --locked --workspace --all-features
cargo run -p writwell-cli --locked -- --help
cargo run -p writwell-cli --locked -- --version
pnpm --dir frontend install --frozen-lockfile
pnpm --dir frontend format:check
pnpm --dir frontend lint
pnpm --dir frontend typecheck
pnpm --dir frontend test
pnpm --dir frontend build
pnpm --dir integration/mcp install --frozen-lockfile
node --test --test-concurrency=1 integration/mcp/demo.test.mjs
node --test --test-concurrency=1 integration/mcp/adversarial.test.mjs
pnpm --dir integration/mcp test:browser
python -m unittest discover -s scripts -p 'test_*.py'
python scripts/candidate.py build --output <private-local-output>
python scripts/candidate.py verify <archive> --commit <full-commit> --sha256 <trusted-digest> --extract <fresh-directory>
python scripts/test_packaged_preview.py <install> <archive> <full-commit> <trusted-digest>
node scripts/check-docs.mjs
git diff c176234..HEAD --check
```

Hosted advisory, crash-checkpoint build, source MCP, source browser, packaged browser, and independent MCP checks are defined by the [pinned workflow](../../../.github/workflows/ci.yml). For a later documentation revision, use the [private workflow history](https://github.com/shikhar-sahay/writwell/actions/workflows/ci.yml?query=branch%3Amain) and match the exact delivered commit. Package hashes are per build and source commit.

The first Windows package passed in the [first hosted run](https://github.com/shikhar-sahay/writwell/actions/runs/49722505764), where Ubuntu failed the new authentication check. The second run passed Ubuntu and the Windows standalone gates, then reported a Windows I/O failure during scripted logout. The native logout route does not consume a body. The preview uses a bodyless POST and requires the real 204 response, then checks that the revoked cookie receives 401 on a fresh connection. No authentication assertion or server control was weakened. Locate the final run by its exact commit in the private workflow history.
