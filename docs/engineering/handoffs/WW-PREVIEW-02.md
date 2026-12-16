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

## Owner boundary

Engineering installation and synthetic testing remain local or in the existing private CI. No evaluator was contacted, no feedback was transmitted and no payload or artifact URL was sent to anyone. Release, licensing, redistribution, recipient and platform selection, support, retention, consent and acceptable provenance remain owner decisions. [Owner decision record](../../release/preview/authorization.md)
