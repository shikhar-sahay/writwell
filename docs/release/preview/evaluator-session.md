# Synthetic evaluator session

Plan 30–60 minutes for a supported host with prerequisites installed. Time spent downloading, seeking support or reviewing an approval varies. Start from the [platform installation block](evaluator-start.md) and keep the same evaluation directory and shell. Use the [versioned result reference](expected-results.md) as you work.

| Time budget | Exercise | Record |
| --- | --- | --- |
| 5–15 min | Verify the independent package metadata and run doctor, setup and smoke | Identity, integrity, prerequisites, smoke outcome and setup run name |
| 10–20 min | Inspect policy, denial and one-use approval in the tour | Resource and plan, independent effect observations and consumed grant |
| 5–10 min | Observe restart and unknown recovery | Ledger outcome and whether recovery added a dispatch |
| 5–10 min | Verify evidence, observe replay divergence and reproduce a bounded counterexample | Coverage, recorded versus hypothetical results, qualification of bounds |
| 5 min | Prepare local diagnostics and approved-scope feedback, then clean up | Redacted report, any open concern and cleanup result |

## Run the workstation tour

From the same PowerShell session used for the install, run:

```powershell
python $preview tour @flags --report-dir ./tour-report
```

From the same Ubuntu shell, run:

```sh
python3.13 "$preview" tour --synthetic --archive "$archive" --commit "$commit" --sha256 "$expected" --report-dir ./tour-report
```

1. Open the printed loopback address and enter the one-use **Workstation code**. On Overview, check **Runtime health**. Under **Live Sessions**, open the session and review its ledger. Under **Contracts**, read **Active contract**. It is fixed by the bundled fixture configuration. Return to the terminal and press Enter.
2. The runner submits the permitted and denied operations and then waits for approval. Open **Approvals**, select the pending `approval.txt` record, and match the session, tool, action, resource and request shown. Choose **Approve request**, type the exact **Confirmation phrase** shown in the dialog, then choose **Confirm decision**. Compare the state before returning to the terminal. Approval records permission for one exact request. Press Enter to let the fixture resubmit the exact request and consume the grant. Review the allow, deny and consumed-approval records before continuing.
3. At the recovery prompt press Enter. The fixture interrupts its own designated synthetic operation after a local effect. Open the **new** printed address and use its new code. Inspect the **Persistent request ledger** and the unknown outcome. The budget remains charged. Treat an unknown effect as unresolved, check the fixture state independently and avoid resubmitting it. Press Enter to allow the tour to prepare the local analysis inputs.
4. Sign in to the **new analysis workstation** using its own address and code. In **Evidence → Verify evidence**, paste the contents of `evidence.json` into **Evidence bundle JSON**, `public.json` into **Trusted public key JSON**, and `checkpoint.json` into **Trusted checkpoint JSON (optional)**. Use the files from the printed synthetic analysis directory. Choose **Verify bundle**. Lookup of an embedded or bundled key alone does not establish trust for another session.
5. In **Replay Lab**, paste the same evidence, trusted key and checkpoint into their input fields. Paste `demo.yaml` into **Contract YAML** and run the baseline. Switch **Replay mode** to sequential, paste `alternative.yaml` as the contract, and run replay again. Inspect the first divergence and the hypothetical continuation label.
6. In **Verification**, select **Load insecure example**, **Run bounded check**, then **Reproduce counterexample**. For deeper investigation, use **Load restrictive example**, set **Maximum states** to 1, and run again to observe the resource-limit result. Sign out, then press Enter in the terminal to finish. The default tour removes its separate runtime.

Read terminal prompts as you go. The fixture uses short-lived codes and grants and a bounded session. After a code expires, a grant times out, or the tour exits, follow the [support playbook](support-playbook.md). Start a new synthetic tour when safe. The planning window covers installation, the whole exercise, and local feedback.

## Local diagnostics and feedback

These commands use the smoke report as a ready example. Select the actual failing report when diagnosing a failure. To prepare an issue draft, select a diagnostic with a recorded failure or incomplete run.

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

Smoke and tour report `cleanup: removed` on normal completion unless explicitly kept. Cleanup of the separate **setup** workspace is still required. Stop preview processes and run the following with the exact setup run name, such as the name beginning `writwell-preview-` shown in the private terminal message.

```text
python ./installed/examples/preview.py cleanup <setup-run-name>
```

Use `python3.13` in the Ubuntu command. The command prints its target and requires an interactive terminal. Verify the target belongs to this setup, type the exact confirmation it prints, and confirm **Synthetic workspace removed** and that the printed directory is gone. Clean up any other retained tour workspace individually using its own run name. A blocked cleanup needs local investigation. The playbook describes how to preserve evidence and avoid broad deletion.

Review any authorized retention requirement before removing the extracted install, verified archive, verifier inputs and local report directories. Remove only the specifically created evaluation files. Record the cleanup result in the feedback form.
