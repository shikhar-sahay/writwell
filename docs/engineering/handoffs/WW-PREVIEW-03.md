# WW-PREVIEW-03 rehearsal handoff

## Scope and source

Started on clean private main at `115d1f61606bb7417821a41ed63f5b3f0f63f3ec`. The prior engineering reference archives remain bound to `dc5f16ef98437d2f08d112de2ab568b99ec32dca`, whose exact [workflow](https://github.com/shikhar-sahay/writwell/actions/runs/49827340997) passed all twelve jobs. Both stored inner archives were downloaded privately, matched their authenticated wrapper digests, and passed offline source, inventory, notice and registry checks. The [verified registry](../../release/preview/ww-preview-02-verified.json) preserves the complete archive and manifest identities. No candidate was selected for distribution.

## Windows rehearsal

The old installation block failed with `FileNotFound` while looking for the frozen RC-02 archive in the proposed candidate's folder. The alternate engineering toolkit block passed doctor and smoke. The corrected [start guide](../../release/preview/evaluator-start.md) ran with an independent verifier, a fresh extraction outside the source tree, and an allowlisted process environment. Doctor passed. Setup left one tracked workspace and dispatched zero tools. Smoke passed with 21 anchored receipts, nine baseline replay decisions, a reproduced two-step counterexample and upstream count 3 before and after offline analysis. It reported removed state. Closed terminal input interrupted the tour as expected and the resulting diagnostic and local triage draft excluded the pairing code, synthetic payload canary and local evaluation path. An interactive cleanup separately removed the exact Windows setup path. A noninteractive cleanup attempt was correctly refused.

The existing packaged browser suite passed both cases against the extracted Windows reference. It exercised real authenticated health, sessions and contract inspection, allowed and denied requests, pending and consumed approval, unknown recovery, evidence checks, replay, bounded search and inconclusive results. It also checked keyboard focus, accessible labels, error handling, and layouts down to 390 pixels. A separate manual-tour reproduction received TCP port 4045 and Chromium refused it as unsafe. The correction binds IPv4 loopback directly in the dynamic/private port range with bounded retries and keeps explicit operator port selection. The [friction register](../../release/preview/friction-register.md) distinguishes documentation and harness issues from product failures.

## Scope and trust review

The evaluator runner copies only the independently staged verifier files and the exact archive into a new directory. The recipient scripts run with a bounded test duration, system and Python paths, and new temporary and home directories. The actual smoke uses the bundled synthetic fixture and reports recovered uncertainty without resubmitting the ambiguous operation. The regression compares upstream counts across offline work. Diagnostics are reconstructed from bounded allowlisted fields. The browser and runner evidence is limited to the reviewed modes and declared model. Host confinement, real tool or file access, and production behavior are outside this test. Existing package evidence covers forced exit and ownership-lock release. No runtime authorization code, dependency lock or security policy was changed.

The recorded CI run and independent checksum validation establish distinct properties. Signed build attestations were unavailable in WW-PREVIEW-02, and independent native binary reproducibility remains unestablished. The verified registry and owner boundary remain unchanged. The required private candidate jobs run the literal recipient shell blocks on both newly extracted packages. Both exact packages passed and were retrieved for independent offline verification. See the [readiness decision](../../release/preview/launch-decision.md) and [prospective distribution runbook](../../release/preview/distribution-runbook.md).

## Verification commands

```text
python scripts/candidate_registry.py --registry docs/release/preview/ww-preview-02-verified.json --json verify <candidate-id> <archive>
python scripts/test_evaluator_rehearsal.py <exact-archive> --registry <trusted-registry> --candidate <candidate-id>
pnpm --dir integration/mcp test:browser --output <fresh-directory>
python -m unittest discover -s scripts -p "test_*.py"
node scripts/check-docs.mjs
git diff --check
git diff --cached --check
git rev-list --left-right --count HEAD...origin/main
git ls-remote --exit-code origin refs/heads/main
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo build --locked --workspace
cargo test --locked --workspace --all-features
cargo run --locked -p writwell-cli -- --help
cargo run --locked -p writwell-cli -- --version
pnpm --dir frontend install --frozen-lockfile
pnpm --dir frontend format:check
pnpm --dir frontend lint
pnpm --dir frontend typecheck
pnpm --dir frontend test
pnpm --dir frontend build
pnpm --dir frontend audit --json
pnpm --dir integration/mcp install --frozen-lockfile
pnpm --dir integration/mcp audit --json
pnpm --dir integration/mcp test
cargo build --locked --release -p writwell-cli
python scripts/candidate.py build --output <candidate-directory>
python scripts/candidate.py verify <archive> --commit <commit> --sha256 <digest> --extract <scratch>
python scripts/test_packaged_preview.py <install> <archive> <commit> <digest> --runs 4
```

For the browser checks, set `WRITWELL_BINARY` to the extracted reference executable and `WRITWELL_PACKAGED_ACCEPTANCE=1`. The test script executes the literal shell blocks in the start and session guides and collects a redacted summary. Hosted Rust, MCP, defensive, frontend, browser, package and dependency commands are defined in the [quality workflow](../../../.github/workflows/ci.yml).

## Corrected candidate and hosted acceptance

The local Windows release build's complete authenticated tour reached approval review and exact consumption, inspected the recovered unknown outcome, verified a signed bundle against a trusted key and checkpoint, compared baseline and alternate replay, reproduced a bounded counterexample and signed out. The run removed its runtime. It independently counted three invocations before and after offline analysis. The complete Chromium tour passed again from a fresh local extraction of the exact hosted Windows ZIP, with 21 verified receipts and three invocations both before and after offline analysis. Both local runs used normal browser port protections. Two harness-only errors from an incorrect script path and an exact accessible-name selector were corrected before that pass. This was an internal evaluator-perspective exercise.

[Exact implementation CI](https://github.com/shikhar-sahay/writwell/actions/runs/49880284317) passed all 12 required jobs on `764d2ca17bd7ff376c9006f703d82974c5577ab0`. Ubuntu execution was hosted. Both jobs independently exercised four packaged smoke runs, retained-state resume, released the loopback listener and durable owner lock after forced termination, collected a partial diagnostic and verified redaction. Both also ran the recipient guide from a fresh directory using the inner archive and a separately staged verifier.

| Platform | Literal journey | Setup calls | Anchored receipts | Matching baseline decisions | Counterexample steps | Upstream before → after offline | Setup cleanup |
| --- | --- | ---: | ---: | ---: | ---: | --- | --- |
| Windows x86-64 | passed | 0 | 21 | 9 | 2 | 3 → 3 | noninteractive refusal verified |
| Ubuntu 24.04 x86-64 | passed | 0 | 21 | 9 | 2 | 3 → 3 | interactive removal verified |

An isolated local Windows run of the corrected package separately confirmed interactive removal of its exact tracked path. Automated Windows acceptance confirmed that cleanup refuses closed terminal input and kept its test fixture confined to the disposable harness directory. Ubuntu verified both interactive confirmation and absence of remaining runtime paths. Wrong-key and modified evidence were rejected, a valid prefix failed the later trusted checkpoint, baseline replay matched, the alternate policy diverged, and tight exploration limits reported inconclusive.

| Job | Conclusion |
| --- | --- |
| Dependency advisories | success |
| MCP interoperability (windows-latest) | success |
| Private candidate (ubuntu-24.04) | success |
| Browser workstation (ubuntu-24.04) | success |
| Browser workstation (windows-latest) | success |
| Workstation | success |
| Preview tooling safety | success |
| Rust (ubuntu-latest) | success |
| Documentation | success |
| Private candidate (windows-latest) | success |
| Rust (windows-latest) | success |
| MCP interoperability (ubuntu-latest) | success |

| Platform | Workspace Rust | MCP subprocess | Packaged defensive | Browser | Packaged browser | Repeated package smoke |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Windows | 78 | 24 | 20 | 2 | 2 | 4 |
| Ubuntu | 78 | 24 | 20 | 2 | 2 | 4 |

Hosted frontend passed 6 tests. Preview tooling safety passed 35 Python tests. The two package jobs also passed the pinned Python MCP interoperability run, candidate unit subset and one literal-guide journey each. The workspace Rust suites reported zero failures and zero ignored. The documentation job checked 68 required documents, 93 Markdown files and 501 local targets. The documentation-only closeout passed the local documentation and diff checks. Its push skips CI to avoid creating another candidate for the evidence revision.

## Private engineering archive evidence

The [verified registry](../../release/preview/ww-preview-03-verified.json) preserves all prior archive records and appends one engineering-only candidate per platform. Both authenticated private wrappers matched the Actions wrapper digest and exact run. Both inner archives matched the producer checksum and external record, with a valid source, build identity, path inventory, file hashes and license notice inventory. Neither download nor verification established owner approval.

| Platform | Private artifact ID | Inner archive bytes | Manifest-listed files | Inner archive SHA-256 | Manifest SHA-256 |
| --- | --- | ---: | ---: | --- | --- |
| Windows x86-64 | `17036844643` | 5,983,367 | 246 | `3c3da9e808978457102630da06b8661a99026be1d5ded41e21648d99999b833b` | `b5aac0262d26c5ce0526c9e6c0b4f765b264e2d71e06ab37fa0028c17d66d0e6` |
| Ubuntu 24.04 x86-64 | `17038890745` | 6,334,719 | 248 | `6f2d7429ee6580c360ed384c0be25bedafd737c0c314414c9503831999e8665f` | `d591c12e6111dd799e3b33040a71ecc821a813e9f67b55210d95d19b16c19a3a` |

- Windows x86-64 artifact retention recorded through `2026-12-30T19:17:15Z`.
- Ubuntu 24.04 x86-64 artifact retention recorded through `2026-12-30T19:11:48Z`.

The verified wrapper SHA-256 values were `27ecd2642bd09ada7e3b8c6d315b931294ddb842db2b1a01ab8259ef00a22052` for Windows and `7f3e09194e7aa9d32981f9f152d148fb1ee9edce35e6ae9fc2358f60f06b85ac` for Ubuntu. The verifier checked the dependency notice inventory with 129 Windows entries and 130 Ubuntu entries.

Authenticated digest-subject lookup returned HTTP 404 on both current archives. No signed build attestation was available for verification. The result leaves eligibility, visibility and existence unresolved.

CI provenance remains recorded-only. Independent native rebuild reproducibility remains unestablished. The historical review's deterministic repackaging result applies to identical compiled inputs. Owner decisions on redistribution rights, name use and provenance tolerance remain separate.

## Implementation commits

- `79fada2d99c0f1c6b024bdcc5026bffddc5c1a78` fix: select browser-compatible workstation loopback ports
- `565753562bcaadc649e9022a57ad9ea020a04c96` test: rehearse the evaluator guide from private packages
- `764d2ca17bd7ff376c9006f703d82974c5577ab0` docs: prepare controlled private preview evaluation and owner decision

## Owner gate

HOLD. Recommend the corrected WW-PREVIEW-03 pair for owner consideration on the exact selected host per participant. The proposed scope is one or two named, synthetic-only evaluators. Recipient identity, platform, legal and redistribution terms, private delivery and independent trust routes, support, timing, retention and consent remain unresolved. No recipient was contacted, no distribution was performed and no approval field was changed.
