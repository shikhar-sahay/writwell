# WW-PREVIEW-03 rehearsal handoff

## Scope and source

Started on clean private main at `115d1f61606bb7417821a41ed63f5b3f0f63f3ec`. The prior engineering reference archives remain bound to `dc5f16ef98437d2f08d112de2ab568b99ec32dca`, whose exact [workflow](https://github.com/shikhar-sahay/writwell/actions/runs/49827340997) passed all twelve jobs. Both stored inner archives were downloaded privately, matched their authenticated wrapper digests, and passed offline source, inventory, notice and registry checks. The [verified registry](../../release/preview/ww-preview-02-verified.json) preserves the complete archive and manifest identities. No candidate was selected for distribution.

## Windows rehearsal

The old installation block failed with `FileNotFound` while looking for the frozen RC-02 archive in the proposed candidate's folder. The alternate engineering toolkit block passed doctor and smoke. The corrected [start guide](../../release/preview/evaluator-start.md) ran with an independent verifier, a fresh extraction outside the source tree, and an allowlisted process environment. Doctor passed. Setup left one tracked workspace and dispatched zero tools. Smoke passed with 21 anchored receipts, nine baseline replay decisions, a reproduced two-step counterexample and upstream count 3 before and after offline analysis. It reported removed state. Closed terminal input interrupted the tour as expected and the resulting diagnostic and local triage draft excluded the pairing code, synthetic payload canary and local evaluation path. An interactive cleanup separately removed the exact Windows setup path. A noninteractive cleanup attempt was correctly refused.

The existing packaged browser suite passed both cases against the extracted Windows reference. It exercised real authenticated health, sessions and contract inspection, allowed and denied requests, pending and consumed approval, unknown recovery, evidence checks, replay, bounded search and inconclusive results. It also checked keyboard focus, accessible labels, error handling, and layouts down to 390 pixels. A separate manual-tour reproduction received TCP port 4045 and Chromium refused it as unsafe. The correction binds IPv4 loopback directly in the dynamic/private port range with bounded retries and keeps explicit operator port selection. The [friction register](../../release/preview/friction-register.md) distinguishes documentation and harness issues from product failures.

## Scope and trust review

The evaluator runner copies only the independently staged verifier files and the exact archive into a new directory. The recipient scripts run with a bounded test duration, system and Python paths, and new temporary and home directories. The actual smoke uses the bundled synthetic fixture and reports recovered uncertainty without resubmitting the ambiguous operation. The regression compares upstream counts across offline work. Diagnostics are reconstructed from bounded allowlisted fields. The browser and runner evidence is limited to the reviewed modes and declared model. Host confinement, real tool or file access, and production behavior are outside this test. Existing package evidence covers forced exit and ownership-lock release. No runtime authorization code, dependency lock or security policy was changed.

The recorded CI run and independent checksum validation establish distinct properties. Signed build attestations were unavailable in WW-PREVIEW-02, and independent native binary reproducibility remains unestablished. The verified registry and owner boundary remain unchanged. The required private candidate jobs run the literal recipient shell blocks on both newly extracted packages. Final acceptance is pending their exact CI evidence. See the [readiness decision](../../release/preview/launch-decision.md) and [prospective distribution runbook](../../release/preview/distribution-runbook.md).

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
```

For the browser checks, set `WRITWELL_BINARY` to the extracted reference executable and `WRITWELL_PACKAGED_ACCEPTANCE=1`. The test script executes the literal shell blocks in the start and session guides and collects a redacted summary. Hosted Rust, MCP, defensive, frontend, browser, package and dependency commands are defined in the [quality workflow](../../../.github/workflows/ci.yml).

## Owner gate

HOLD. Consider the corrected WW-PREVIEW-03 pair after final verification on the exact selected host per participant. The proposed scope is one or two named, synthetic-only evaluators. Recipient identity, platform, legal and redistribution terms, private delivery and independent trust routes, support, timing, retention and consent remain unresolved. No recipient was contacted, no distribution was performed and no approval field was changed.
