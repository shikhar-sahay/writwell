# WW-PREVIEW-02 engineering handoff

## Baseline

Started from authenticated private main at `f99e5975dd39075605411f84b7462ea93fd2d348`, clean and synchronized. The [WW-PREVIEW-01 hosted run](https://github.com/shikhar-sahay/writwell/actions/runs/49725288032) passed all 12 jobs. The archived Windows and Ubuntu logs confirmed two contained runs per platform, 21 signed receipts, nine baseline replay decisions, a reproduced depth-two counterexample and an unchanged upstream count of three during offline analysis. The recorded baseline includes 77 Rust tests, 24 MCP subprocess tests, 20 defensive entries, six Vitest tests, 14 Python tests and two packaged Chromium cases per platform. The [prior handoff](WW-PREVIEW-01.md) records the previous quality gates.

Authenticated private run and artifact records were inspected. The four historical wrappers and inner archives were independently hashed and checked. The [registry](../../release/preview/candidates.json) records exact inner digests, manifest digests and compatibility. The WW-RC-02 frozen commit remains `40cd623695e8f3a7c3bb2cbad84549a7134fa4a9`. Engineering succession leaves its distribution status and original bytes unchanged.

## Implementation

- [Candidate registry](../../release/preview/candidates.md) lists, inspects, verifies and compares local archives. Strict JSON, exact schemas, hash and native architecture checks, bounded ZIP and USTAR processing, and notice inventory checks precede extraction. The independent verifier executes no package binary.
- Private CI builds once per platform, verifies and extracts those bytes for acceptance, and writes a per-build registry snapshot beside the existing private artifacts. Clean builds package tracked scripts and documentation from the Git commit’s bytes. This avoids checkout-dependent line endings without discarding a meaningful diff during comparison.
- [Diagnostics](../../release/preview/diagnostics.md) use explicit reports or atomically published checkpoints in retained synthetic workspaces. They classify observed failures without treating a timeout as a diagnosis and exclude unstructured environment or process output. The local [triage draft](../../release/preview/triage.md) reports separate severity and impact and fingerprints compatible symptoms using stable allowlisted keys.
- Packaged acceptance runs four isolated smoke evaluations per platform, compares signer identities and check outcomes, and checks that a forced runner stop releases the workstation port and the durable gateway owner lock. It also verifies the partial retained diagnostic, closed-input interruption, local triage, resume, redaction and disposable cleanup. The Python interruption test injects a mid-cleanup stop and verifies a guarded retry.

## Trust and rebuild observations

The private repository is personally owned, authenticated reads worked, and an attestation lookup for a known subject returned HTTP 404. GitHub documents Enterprise Cloud eligibility for private artifact attestations. Eligibility and signed-private provenance were not established. No signing key or attestation was created. The registry presents independently expected digests, manifest validity, CI recording, signed evidence, rebuild status and owner approval separately. [GitHub documentation](https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations)

The prior local Windows archive and the hosted WW-PREVIEW-01 Windows archive embedded the same source commit. The new comparison reported matching workstation assets and top-level build metadata, different archive and manifest digests, a different native executable, different COFF timestamps, and six differing preview source or guide files. These observations do not demonstrate full native reproducibility. The comparator reports raw differences without normalizing them. The earlier independently rebuilt Windows executables also differed. [Prior rebuild evidence](../../release/review/reproducibility.md)

## Observed Windows checkpoint

The first extracted package exposed a Unicode fixture-name mismatch in the local harness. The fix keeps the Unicode fixture name using explicit escapes. Windows engineering archive `60c34e701d211f74e5d74d29a0e64054cabf913c` (SHA-256 `f4eeb5fc299b26b7a0007172a090563a27ba4d7120478d5ad4bd951613babdf4`) passed all four campaign runs with zero fixture timeouts. The signatures used distinct identities, 21 receipts anchored, nine replay decisions matched, and the two-step counterexample reproduced. Offline analysis left the upstream count at three. Offline resume, interrupted cleanup, forced supervisor exit, port release, owner-lock release, diagnostic redaction and a local issue draft were exercised. The local Python tests passed 34 cases. The generated issue draft for a closed-input tour records `interrupt` in `workstation_auth`, unknown cause, and unassessed severity.

## Verification commands

```text
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo build --locked --workspace
cargo build --locked -p writwell-runtime --example m3_checkpoint --features test-checkpoints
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
python scripts/candidate_registry.py --json verify <id> <archive>
python scripts/candidate_registry.py --json compare <first> <second> --left-sha256 <digest> --right-sha256 <digest>
python scripts/candidate.py build --output <fresh-directory>
python scripts/candidate.py verify <archive> --commit <commit> --sha256 <digest> --extract <fresh-parent>
python scripts/test_packaged_preview.py <install> <archive> <commit> <digest> --runs 4
node scripts/check-docs.mjs
git diff --check
git rev-list --left-right --count HEAD...origin/main
git ls-remote --exit-code origin refs/heads/main
```

Use the extracted binary for browser acceptance with `WRITWELL_BINARY` set to that binary and `WRITWELL_PACKAGED_ACCEPTANCE=1`. The pinned private workflow covers source and packaged browser tests, independent Python MCP interoperability, the crash-checkpoint binary, advisories and the packaged matrix. Match the queried run’s head SHA to the delivered commit in the [private workflow history](https://github.com/shikhar-sahay/writwell/actions/workflows/ci.yml?query=branch%3Amain).

## Hosted acceptance and engineering artifacts

The continuation recovered an unchanged, clean checkout at `a4c1e38326edbfdf917322d9fe6e90a2441a9107`. Its [exact run](https://github.com/shikhar-sahay/writwell/actions/runs/49731110857) passed all twelve jobs and both private wrapper and archive checks. The review found that a transport timeout on an authentication request could be summarized as an authentication failure. The correction preserves a deadline with unknown cause, and a focused Python regression verifies the classification.

The [final implementation run](https://github.com/shikhar-sahay/writwell/actions/runs/49827340997) for `dc5f16ef98437d2f08d112de2ab568b99ec32dca` passed all twelve jobs. The matrix included Rust, MCP interoperability, browser workstation and private packaged acceptance on both platforms, plus frontend Workstation, Documentation, Dependency advisories and Preview tooling safety. The two packaged jobs also ran the independent Python MCP client and server and checked the sidecar against the exact archive. All required checks ran. Linux execution evidence came from hosted CI.

| Engineering archive | Private artifact ID | Inner bytes | Inner SHA-256 | Manifest SHA-256 | Manifested files | Dependency notice records |
| --- | --- | ---: | --- | --- | ---: | ---: |
| Windows x86-64 ZIP | 17013758853 | 5,982,824 | `a1e96d1a7bc10f75874c8b9b6b46fd3c8fd8ad75bb0fe1373845b0aed04c41d6` | `f62245bd9cc2e0811811cb97df96775a9dcb8ce5e33e344902846d8c6d68c109` | 246 | 129 |
| Ubuntu 24.04 x86-64 tar.gz | 17014987357 | 6,333,360 | `25c72f0a42c0800390f1e1c0af0e6ccb01faaf111c20d17872897c42ab0ee5f8` | `b8bd9488350498804c6c10e9339f1724264b2a4070a22135e808f0b49e10a657` | 248 | 130 |

Use `python scripts/candidate_registry.py --registry docs/release/preview/ww-preview-02-verified.json --json verify <id> <archive>` with either recorded platform ID. A focused check independently rejected archive, source-commit and manifest-digest substitutions on a recovered engineering archive.

Both archives were retrieved through authenticated private access. The wrapper bytes matched the authenticated metadata. The archive bytes were then checked against digests obtained from the producer job logs and checked against the exact source commit, manifest inventory, file bytes, native format, notice references and external registry record. The [verified registry snapshot](../../release/preview/ww-preview-02-verified.json) binds both archives to the tested implementation. It also preserves the four original registry entries. The snapshot lives beside the documentation, outside the archives.

### Verification results

- Local and hosted Rust acceptance each passed 77 tests with zero failures or ignored tests. Formatting, Clippy, locked builds and help and version checks passed.
- Local serial MCP acceptance and both platform MCP jobs passed 24 of 24 cases. The local serial defensive run and each private packaged job passed 20 of 20 entries.
- Frontend format, lint, typecheck and build passed with six passing Vitest tests. Each source and packaged Chromium job passed both scenarios. The corrected Python suite passed 35 tests, including the timeout classification regression.
- Four synthetic runs per platform passed with zero fixture timeouts. Each run verified 21 anchored receipts, matched nine baseline replay decisions, reproduced a two-step counterexample and left the independent upstream count at three before and after offline analysis.
- Closed input, forced supervisor exit, retained resume and partial checkpoint diagnosis passed. The forced exit released the workstation port and the gateway owner lock. A focused regression also verifies that interrupted tracked-workspace cleanup can be retried.
- Diagnostic and triage tests rejected or excluded unsafe, oversized and malformed observations, raw authentication strings, private paths and payload canaries. The retained checkpoint kept its last committed state after a partial write. The closed-input issue example reported `workstation_auth`, `interrupt`, unknown cause, unassessed severity and fingerprint `5868c465432b8475a23a7e42`.

The local Windows package at `a4c1e38` was repackaged twice with identical compiled inputs. Both archives and manifests matched. The five workstation files matched the independent local frontend build and both hosted platform builds. On the same source, local and hosted Windows archives differed in `writwell.exe`, its COFF timestamp, the manifest and the archive digest. The workstation files also matched between the final hosted archives. Independent native rebuild reproducibility remains unestablished. Authenticated attestation lookups returned HTTP 404 for both final archive digests.

### Acceptance reconciliation

| Requirement | Disposition | Evidence |
| --- | --- | --- |
| Baseline, registry schema, historical preservation and same-platform supersession | Complete and verified | Exact baseline and implementation jobs, registry regressions and independently checked history. |
| Archive verification, bounds, architecture, contents and separate trust fields | Complete and verified | Authenticated wrappers and independent inner hashes, strict offline verifier, registry checks and defensive parser tests. |
| Cryptographically signed build provenance | Blocked | No signing capability was established and the private lookup provided no accessible attestation. The required unavailability status is reported. |
| Repackaging, frontend and native build comparison | Complete and verified | Archive and manifest equality for identical inputs, five matching frontend files and differing native Windows bytes. No independent native reproducibility claim. |
| Diagnostics, redaction, failure classification, local triage and duplicate grouping | Complete and verified | Local Python regressions, actual synthetic diagnostic and draft, forced-stop collection in both packages. |
| Reliability, interruption, cleanup and Windows and Ubuntu acceptance | Complete and verified | Four successes per platform, both owned resources released, guarded cleanup retry and no additional upstream calls. |
| Documentation, private Git delivery and owner restrictions | Complete and verified | Documentation gate, exact implementation run, post-implementation documentation checks and unchanged HOLD. |
| Recipient distribution authorization | Not applicable to engineering acceptance | This milestone leaves all recipient approvals and publication decisions with the owner. |

### Milestone commits

| Commit | Work |
| --- | --- |
| `ef1d488` | Register private candidates and verify archives offline |
| `c8163eb` | Capture and sanitize local preview diagnostics |
| `e59d4a2` | Draft private preview issues locally from sanitized evidence |
| `cac5bab` | Share candidate admission and package commit-owned preview tools |
| `63576a8` | Stabilize packaged preview repetition and interruption in private CI |
| `60c34e7` | Keep Unicode fixture names stable and label adjacent checksums |
| `a4c1e38` | Record candidate trust, support workflows and owner gate |
| `dc5f16e` | Preserve workstation diagnostic timeout classification |
| Documentation closeout | Record results and the externally bound registry snapshot |

The closeout is a documentation and evidence record. It uses the existing documentation-closeout convention to avoid rebuilding packages under a different source identity. Documentation and Git diff checks run locally for that successor. The exact binary-source commit and hosted test evidence are the implementation run above.

## Owner boundary

Engineering installation and synthetic testing remain local or in the existing private CI. No evaluator was contacted, no feedback was transmitted and no payload or artifact URL was sent to anyone. Release, licensing, redistribution, recipient and platform selection, support, retention, consent and acceptable provenance remain owner decisions. [Owner decision record](../../release/preview/authorization.md)
