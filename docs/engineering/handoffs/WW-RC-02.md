# WW-RC-02 private preview handoff

## Decision and scope

Preparation and internal validation completed December 16, 2026 IST. The candidate is ready for a controlled private preview within the documented Windows and Ubuntu scope. The owner decision fields are pending and the preview is on hold. The proposal uses one or two named recipients, synthetic data, the bundled fixture and an approved local client. The six deliverables are indexed in the [preview readiness assessment](../../release/preview/README.md).

The existing assignment checkout started as clean local `main` at `40cd623695e8f3a7c3bb2cbad84549a7134fa4a9`. At entry, `git ls-remote origin refs/heads/main` returned the same hash. The private GitHub connector returned 404 for this repository, while the configured Git credential helper allowed authenticated Git and REST checks. Git authenticated again on December 16. The [reviewed run](https://github.com/shikhar-sahay/writwell/actions/runs/49557027452) matched the candidate and returned 11/11 successful jobs. GitHub reported both artifacts unexpired. The preparation phase ended with a local documentation commit. The reviewed commit and private run identify the binaries used in every check.

## Observed checks

| Check | Command or evidence | Result |
| --- | --- | --- |
| Authentic candidate association | Authenticated Git and GitHub REST repository, workflow run, job and artifact records | Private main at the reviewed commit. IDs 16886654377 and 16886248197. Expected expiry December 29, 14:06 UTC Windows and 14:03 UTC Ubuntu. |
| Package contents | `python scripts/candidate.py verify <retained-archive> --commit 40cd623695e8f3a7c3bb2cbad84549a7134fa4a9 --sha256 <trusted-inner-hash>` for both platforms, plus `--extract <fresh-temporary-parent>` for Windows | Both inner hashes matched. Windows 5,912,778 bytes and 232 manifest files. Ubuntu 6,270,696 bytes and 234 manifest files. |
| Standalone Windows acceptance | From a fresh extraction outside the checkout, `writwell.exe --version`, `python examples/demo.py --smoke` and `python examples/demo.py --setup <unused-directory>`. Used the absolute binary to run `gateway validate` and `gateway inspect` against the generated config | Writwell 0.1.0-dev.0 with Python 3.13.5. Nine verified receipts, three matching replay decisions, depth-two counterexample, upstream 2 to 2. Setup validated and MCP discovery found one pinned write tool. |
| Packaged browser acceptance | `WRITWELL_BINARY` set to the absolute freshly extracted executable, `WRITWELL_PACKAGED_ACCEPTANCE=1`, then `pnpm.cmd --dir integration/mcp test:browser --grep 'authenticated browser workflows use the real gateway and offline engines' --output <temporary-directory>` | 1/1 passed in 48.4 s. The existing acceptance asserts browser authority, exact single-use approval, denial, interrupted recovery without redispatch and offline verification. It exported 18 receipts and observed upstream 3 to 3 during offline work. |
| Guided sample and clean restart | Temporary stdlib driver reused the installed package's `examples/demo.py` fixture functions. It sent the guide's exact synthetic calls and used `operator approvals show`, `operator approvals approve` with the exact local confirmation, two gateway runs with the same state, and the guide's offline commands | Independent counts `0, 1, 1, 1, 2, 2, 2, 2` across initial, allow, deny, pending, approved, repeated, restart and offline. The approval was consumed, 14 receipts were checkpoint-anchored, and five replay decisions matched. Workstation approval used the separate browser check. |
| Recipient cleanup | Confirmed the candidate processes were stopped and resolved each Windows removal target inside the dedicated review scratch directory | Removed the fresh extraction and two synthetic work directories. The original retained archives and check logs remained available. |
| Ubuntu execution | Exact Ubuntu producer-job logs, in addition to the local archive check | Hosted extraction and smoke passed with nine verified receipts, three replay decisions and count 2 to 2. Both hosted browser cases passed. Ubuntu execution evidence for this task is from CI. |
| Docs and Git | `node scripts/check-docs.mjs`, `git diff --check` and staged scope review | Preview materials and handoff linked from existing indices. Runtime code and dependency inputs excluded from the documentation change. |

The source handoff supplied the historical compatibility, security, rebuild and performance claims. This task did not repeat those suites. The [readiness assessment](../../release/preview/README.md) records which claims were checked here, which are inherited and which decisions remain open.

## Owner gate

Before any external access, use the [authorization checklist](../../release/preview/authorization.md) to record named recipients, their supported environments, private delivery and checksum confirmation, approved terms and redistribution rights, provenance policy, coordinator and escalation channels, access dates and cleanup and retention decisions. Recheck artifact availability and inner SHA-256 before the approved handoff. A fresh Windows or Ubuntu participant report remains an acceptance criterion for each approved platform. The [exit and decision record](../../release/preview/exit.md) defines closure, hold and return-to-engineering outcomes.

## WW-RC-02 documentation closeout

The closeout started on clean local `main` at `70d50d600d5a74645d31f4bf3793953e1bfc727d`, one commit ahead of authenticated private `main` at `40cd623695e8f3a7c3bb2cbad84549a7134fa4a9`. Review found 13 Markdown files in the preparation commit and no secrets, unintended changes or candidate inputs in the diff. The preparation commit is preserved as the parent of the documentation closeout.

The reviewed binary source remains `40cd623695e8f3a7c3bb2cbad84549a7134fa4a9`. The preparation commit and its closeout successor are documentation revisions. The exact [reviewed binary workflow](https://github.com/shikhar-sahay/writwell/actions/runs/49557027452) passed 11/11 jobs. Authenticated artifact metadata reported both archives unexpired, and `python scripts/candidate.py verify <archive> --commit <reviewed-binary-commit> --sha256 <expected-digest>` rechecked both retained inner archives and manifests.

| Reviewed inner archive | Artifact ID | SHA-256 |
| --- | --- | --- |
| Windows ZIP | 16886654377 | `b306978f885eb03ac2faac1e4960c7b217ec4de32abc97faf80035f6f4976d7b` |
| Ubuntu tar.gz | 16886248197 | `02e7f77d8f7c6ae955f3d2a72cb01dd26321742d7e29c5c4c4534081c037577e` |

The existing Quality gates workflow builds and uploads new Windows and Linux candidates on pushes to `main`. The documentation closeout uses GitHub’s `[skip ci]` directive for this push, so the hosted Documentation job and the rest of the workflow are skipped together. `node scripts/check-docs.mjs` and `git diff --check` are the local closeout gates. The frozen binaries use the earlier run as their CI evidence. A replacement candidate requires a fresh verification cycle. [GitHub workflow skip behavior](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/skip-workflow-runs)

The [owner decision form](../../release/preview/authorization.md) defaults every unresolved authorization to **Not authorized**. No recipients were approved or contacted. No artifact URLs or binaries were sent to recipients, and the synthetic-only cohort remains on hold.
