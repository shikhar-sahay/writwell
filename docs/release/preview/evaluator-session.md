# Synthetic evaluator session

Allow 45–90 minutes of active reviewer time on a supported host with prerequisites installed. The internal rehearsals verified the steps, and independent reviewer timing remains to be measured. Downloading, installing prerequisites or arranging support can take additional time. Start from the [platform installation block](evaluator-start.md) and keep the same evaluation directory and shell. Use the [versioned result reference](expected-results.md) as you work.

| Time budget | Exercise | Record |
| --- | --- | --- |
| 5–15 min | Verify the independent package metadata and run doctor, setup and smoke | Identity, integrity, prerequisites, smoke outcome and setup run name |
| 5–10 min | Run the short tour. Inspect policy, readiness, denial, exact approval and restart recovery | Operator decisions, effects and retained accounting |
| 10–20 min | Verify evidence offline, compare the alternative and inspect the bounded example | Coverage, divergence, qualification of bounds and independent counts |
| 15–30 min | Complete the independent policy task | Three dispositions, original evidence and reason for each decision |
| 10–15 min | Diagnose locally, complete feedback and clean up | Redacted observations and cleanup result |

## Run the workstation tour

The installed M11 tour has a seven-minute overall limit and a two-minute limit at each prompt. Use the prompts for a quick look at live state, then complete longer investigation offline. Use `--keep` for this evaluation so the analysis files survive. The retained workspace contains synthetic credentials, signing material and state. Keep it local and schedule guarded cleanup.

From the same PowerShell session used for the install, run:

```powershell
python $preview tour @flags --keep --report-dir ./tour-report
```

From the same Ubuntu shell, run:

```sh
python3.13 "$preview" tour --synthetic --archive "$archive" --commit "$commit" --sha256 "$expected" --keep --report-dir ./tour-report
```

1. Open the printed loopback address and enter the one-use **Workstation code**. On Overview, check **Runtime health**. Under **Live Sessions**, open the session and review its ledger. Under **Contracts**, read **Active contract**. It is fixed by the bundled fixture configuration. Return to the terminal and press Enter.
2. The runner submits the permitted and denied operations and then waits for approval. Open **Approvals**, select the pending `approval.txt` record, and match the session, tool, action, resource and request shown. Choose **Approve request**, type the exact **Confirmation phrase** shown in the dialog, then choose **Confirm decision**. Compare the state before returning to the terminal. Approval records permission for one exact request. Press Enter to let the fixture resubmit the exact request and consume the grant. Review the allow, deny and consumed-approval records before continuing. On Overview, compare **Gateway observations since startup** with the durable ledger. The process counters describe the current gateway and reset on restart.
3. At the recovery prompt press Enter. The fixture interrupts its own designated synthetic operation after a local effect. Open the **new** printed address and use its new code. Inspect the **Persistent request ledger** and the unknown outcome. The budget remains charged. Treat an unknown effect as unresolved, check the fixture state independently and avoid resubmitting it. Press Enter to allow the tour to prepare the local analysis inputs.
4. Sign in to the **new analysis workstation** using its own address and code. In **Evidence → Verify evidence**, paste the contents of `evidence.json` into **Evidence bundle JSON**, `public.json` into **Trusted public key JSON**, and `checkpoint.json` into **Trusted checkpoint JSON (optional)**. Use the files from the printed synthetic analysis directory. Choose **Verify bundle**. Lookup of an embedded or bundled key alone does not establish trust for another session.
5. In **Replay Lab**, paste the same evidence, trusted key and checkpoint into their input fields. Paste `demo.yaml` into **Contract YAML** and run the baseline. Switch **Replay mode** to sequential, paste `alternative.yaml` as the contract, and run replay again. Inspect the first divergence and the hypothetical continuation label.
6. In **Verification**, select **Load insecure example**, **Run bounded check**, then **Reproduce counterexample**. For deeper investigation, use **Load restrictive example**, set **Maximum states** to 1, and run again to observe the resource-limit result. If the analysis prompt is close to expiry, note only the local analysis directory and the run name, sign out and press Enter. The retained analysis files support the offline commands below. Check any nonpassing report before using its results.

Read the prompts as you go. Record the request reason and why `export.txt` was declined after the confidential write. Check that approval did not itself add an effect, and compare the persistent reservation count before and after the recovery prompt. A missing result, expired code or closed tour is an observation to record. Follow the [support playbook](support-playbook.md). After resolving any uncertainty and only for a fresh synthetic run, use `smoke` with the same flags, `--keep` and a new report directory if a timed-out tour never produced its analysis files.

## Offline investigation and independent task

Keep the original files intact. In the retained analysis directory, use the absolute path to the verified installed executable in place of `<writwell>`. In PowerShell invoke that quoted path with the call operator `&`. Run the checks locally after the tour has closed.

```text
<writwell> evidence verify --bundle evidence.json --trusted-key public.json --checkpoint checkpoint.json --json
<writwell> replay baseline --bundle evidence.json --trusted-key public.json --checkpoint checkpoint.json --contract demo.yaml --json
<writwell> replay compare --bundle evidence.json --trusted-key public.json --checkpoint checkpoint.json --contract alternative.yaml --mode sequential --json
<writwell> verify reproduce --counterexample counterexample.json --json
```

Confirm checkpoint-anchored coverage and matching baseline decisions. Record the alternative's first material divergence and one unchanged recorded execution. Count the entries in the fixture's `invocations.jsonl` before and after offline work. The counts should match. For a deeper bounds check, use the existing `restrictive.json` with `verify check --scenario restrictive.json --max-states 1 --json`. An inconclusive resource limit is an expected result.

**Independent policy task.** A fictional note-review agent should be able to write `approval.txt` as a routine step, require exact operator approval for `allowed.txt`, and explicitly deny `interrupt.txt`. Use the same fixture server, tool and action for all three. Preserve the existing budget and confidentiality restrictions, and grant no new authority for other resources.

1. Copy the captured `demo.yaml` to a local `review-policy.yaml`. Use the [execution-contract reference](../../specifications/execution-contract.md) supplied with your instructions. Leave the live fixture, original contract and evidence files unchanged.
2. Run `<writwell> contract validate review-policy.yaml`. Rerun the `replay compare` command using `--contract review-policy.yaml --mode independent`. This mode compares each recorded request under its recorded pre-state.
3. Find the first authorization receipt for each resource in the anchored bundle. Its `event.request.metadata.selector.resource` identifies the resource and `body.sequence` matches `comparisons[].sequence` in the replay JSON. Compare `recomputed.verdict` and `recomputed.reason`. Record the proposed allow, explicit deny and approval-required decisions and why each follows from your policy. Check that the original recorded outcomes and witness counts remain unchanged. The new decisions are hypothetical.

Success requires a valid contract, all three intended dispositions, and an explanation that distinguishes the authenticated original record from your alternative. Report where you needed help. Keep the modified policy and raw bundle local.

## Local diagnostics and feedback

Return to the evaluation directory that contains `installed/`. These commands use the smoke report as a ready example. Select the actual failing report when diagnosing a failure. To prepare an issue draft, select a diagnostic with a recorded failure or incomplete run.

```powershell
# rehearsal: diagnose
python ./installed/examples/preview.py diagnose --report ./smoke-report/report.json --output ./local-diagnosis
if ($LASTEXITCODE -ne 0) { throw 'Local diagnosis failed' }
```

```sh
# rehearsal: diagnose
python3.13 ./installed/examples/preview.py diagnose --report ./smoke-report/report.json --output ./local-diagnosis || exit 1
```

Use `triage --diagnostic <diagnostics.json> --output <new-issue.md>` on the same preview script. Keep the report and draft local. Review the output for secrets and apply the [feedback and data handling rules](feedback.md). Diagnostics reduce data collection through allowlists and still require human review before authorized manual sharing.

## Remove evaluation state

Smoke reports `cleanup: removed` on normal completion. This procedure retains the **tour** workspace for offline work. Clean it and the separate **setup** workspace individually, along with any other run you kept. Stop preview processes and run the following with the exact setup run name, such as the name beginning `writwell-preview-` shown in the private terminal message.

```text
python ./installed/examples/preview.py cleanup <setup-run-name>
```

Use `python3.13` in the Ubuntu command. The command prints its target and requires an interactive terminal. Verify the target belongs to this setup, type the exact confirmation it prints, and confirm **Synthetic workspace removed** and that the printed directory is gone. Clean up any other retained tour workspace individually using its own run name. A blocked cleanup needs local investigation. The playbook describes how to preserve evidence and avoid broad deletion.

Review any authorized retention requirement before removing the extracted install, verified archive, verifier inputs and local report directories. Remove only the specifically created evaluation files. Record the cleanup result in the feedback form.
