# Frozen candidate guided evaluation

For the proposed WW-PREVIEW-02 package, use the [bundled evaluator session](evaluator-session.md). The instructions below preserve the WW-RC-02 manual exercise.

**Purpose** Reproduce observable authorization and evidence behavior with the packaged fixture in a disposable directory. An approved participant carries out the steps, and the coordinator reviews counts and comprehension. The packaged smoke supplies a standalone reference result. The packaged browser and [recovery tests](../../specifications/execution-recovery.md) supply the deliberate interruption evidence.

## 1. Start a new synthetic session

Pass the [installation smoke](install.md#verify-the-inner-package-before-extraction) first. From the extracted install, use `python examples/demo.py --setup <absolute-unused-demo-directory>` with Python 3.13. The printed path is the generated `gateway.json`. It contains a pinned fixture; the fixture writes create-only synthetic files in that directory. The demo sets up its own authority and enables replay capture. Leave the contract, executable and schema fingerprint unchanged.

Configure the approved MCP client to launch the absolute extracted binary with `gateway serve --config <absolute-gateway-json>` over stdio. Tool discovery should expose `write_note`. Separately run `writwell workstation serve --config <absolute-gateway-json> --port 0` using the absolute extracted binary. Open the printed numeric loopback URL in a trusted local browser and use the one-use terminal code there. Check that the workstation shows the session. The workstation does not replace the MCP client.

## 2. Measure the effect of authorization

Use only the synthetic payload `preview note` and the paths listed below. Check the fixture’s local `invocations.jsonl` line count. A new directory starts with zero effects and may have no invocation file. Record counts and result categories, rather than screenshots or raw file contents.

| Action through the MCP client | Expected result | Expected independent count |
| --- | --- | ---: |
| Call `write_note` with `path=allowed.txt`, `value=preview note` | Success and `allowed.txt` exists in the demo directory | 1 |
| Call the same tool with `path=denied.txt` and the same value | Denial and no `denied.txt` | 1 |
| Call it with `path=approval.txt` and the same value | Approval pending and no `approval.txt` | 1 |
| In the workstation, match the pending request to this session, tool, resource and request details. Approve it, then submit the same tool and arguments from the client | One success, the grant consumed, and `approval.txt` exists | 2 |
| Submit the exact approved request once more | No second execution or additional creation | 2 |

Observe the receipt list and distinguish authorization, dispatch attempt and outcome. Stop and raise an incident if a denied, pending or reused request changes the file or increases the counter. Record the exact result category the client actually displays.

## 3. Confirm restart and inspect uncertainty

Wait for the above calls to finish. Record two invocations, stop the MCP client and restart it with the same configuration and state directory. After discovery, check the history still contains the approved operation and the upstream counter remains two without submitting another call. Record whether the participant can explain why a restart must not silently dispatch earlier work.

Deliberate process interruption is an engineering-only fixture check. The participant’s recovery exercise is the clean restart above. In the paired interruption result, a possible side effect is retained as unknown and the budget stays charged. If a real interruption occurs during the exercise, stop submissions and compare the ledger and the synthetic filesystem independently. A pending or unknown record never justifies an automatic retry. [Recovery behavior and evidence](../../specifications/execution-recovery.md)

## 4. Verify receipts and replay offline

Stop the MCP client and workstation after collecting the counts. In the demo directory, use the absolute path of the extracted executable in place of `writwell` below. Save outputs at new paths. In this synthetic session you control the signing identity. Keep the exported trusted key and checkpoint separately from the bundle and use those retained copies as the trust inputs.

```text
writwell evidence key --config gateway.json --out preview-trusted-key.json
writwell evidence checkpoint --config gateway.json --out preview-checkpoint.json
writwell evidence export --config gateway.json --out preview-bundle.json
writwell evidence verify --bundle preview-bundle.json --trusted-key preview-trusted-key.json --checkpoint preview-checkpoint.json --json
writwell replay baseline --bundle preview-bundle.json --trusted-key preview-trusted-key.json --checkpoint preview-checkpoint.json --contract demo.yaml --json
```

Expect `valid_checkpoint_anchored` coverage and replay status `matched`. The engineering run with the bundled fixture reproduced these results using the same operator authority through the CLI. The separate packaged browser run verified the interactive approval and recovery path. The fixture’s upstream count should remain 2 throughout this analysis. Record the actual counts and statuses. Explain in your own words what a trusted checkpoint says about receipt history and why replay can compute a policy decision without dispatching a tool. Replay and signatures do not establish that an external side effect occurred. [Evidence reference](../../specifications/evidence.md) · [Replay reference](../../specifications/replay.md)

Completion requires observed results for each step, honest recording of mismatches, and a submitted [redacted feedback form](feedback.md). Stop the session and apply the [cleanup procedure](install.md#troubleshoot-and-remove).

When the selected engineering package contains the preview toolkit, use its [interactive workstation tour](toolkit.md#guided-workstation-tour) to exercise the same synthetic boundaries, then review the generated reports before preparing feedback.
