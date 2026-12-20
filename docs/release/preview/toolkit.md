# Writwell synthetic preview toolkit

This guide applies to an engineering package that contains `examples/preview.py`. The original WW-RC-02 archives have their own installation instructions and frozen identities. Use the engineering package only for local synthetic testing until the owner authorizes a specific package and cohort.

For WW-EVAL-01, obtain the [M11 evaluator start guide](evaluator-start.md) and independently staged verification files from the authorized coordinator. Use the exact approved platform and candidate record. The commands below also support installation of a known engineering archive after its identity is verified.

## Verify and run

Use Windows x86-64 with the Microsoft Visual C++ v14 x64 runtime, or Ubuntu 24.04 x86-64 with glibc 2.39 and libgcc. Install Python 3.13 or later using a trusted local source. A browser is needed for the guided workstation tour. The automated workflow requires no npm packages, accounts, credentials, paid services or external MCP tools. The fixture uses MCP 2026-07-28 over stdio.

Obtain the full source commit and archive SHA-256 through an independently trusted channel. Verify the archive before extracting it or running any bundled Python. Use a fresh destination. The manifest ties the files to the verified archive. Signed build provenance is a separate requirement and has not been independently verified.

**PowerShell**

```powershell
# Set these to the local archive path and the two independently supplied values.
$archive = (Resolve-Path 'path-to-engineering-candidate.zip').Path
$expected = 'replace-with-expected-sha256'
$commit = 'replace-with-full-source-commit'
if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant() -ne $expected) {
    throw 'Archive digest mismatch'
}
$destination = Join-Path (Get-Location) 'writwell-preview-install'
New-Item -Type Directory -Path $destination -ErrorAction Stop | Out-Null
Expand-Archive -LiteralPath $archive -DestinationPath $destination -ErrorAction Stop
$preview = Join-Path $destination 'examples/preview.py'
python $preview doctor --synthetic --archive $archive --commit $commit --sha256 $expected
python $preview smoke --synthetic --archive $archive --commit $commit --sha256 $expected --report-dir './preview-report'
```

**Ubuntu shell**

```sh
archive="$(realpath 'path-to-engineering-candidate.tar.gz')"
expected='replace-with-expected-sha256'
commit='replace-with-full-source-commit'
printf '%s  %s\n' "$expected" "$archive" | sha256sum --check || exit 1
mkdir ./writwell-preview-install &&
  tar -xzf "$archive" -C ./writwell-preview-install || exit 1
preview=./writwell-preview-install/examples/preview.py
python3.13 "$preview" doctor --synthetic --archive "$archive" --commit "$commit" --sha256 "$expected"
python3.13 "$preview" smoke --synthetic --archive "$archive" --commit "$commit" --sha256 "$expected" --report-dir ./preview-report
```

Use a new report directory for each run. Expect the doctor to pass integrity, runtime, temporary-state and loopback checks, then create a disposable configuration and perform an actual MCP discovery without invoking a tool. Browser detection is advisory. A blocked prerequisite, unsupported platform or failed assertion exits nonzero. The doctor does not terminate other gateway processes. Its isolated state and ephemeral loopback port avoid sharing their runtime resources.

## Guided workstation tour

Run `tour` using the same options as `smoke`. Open only the printed loopback address in a local browser and enter the one-use code from the terminal. Codes and local paths appear on the local diagnostic stream. Keep that stream private. Follow the prompts in order.

1. Open Overview and Live Sessions. Run the first synthetic calls and inspect the denied resource.
2. Open Approvals and confirm the exact pending synthetic request. Observe that approval alone produces no new tool effect. Return to the terminal to let the fixture resubmit the exact request.
3. Follow the restart prompt. Sign back in at the new loopback address and inspect the unknown execution. The fixture wrote a local file before it disconnected. Writwell preserves uncertainty and does not dispatch the request again.
4. At the final prompt, import `evidence.json`, `public.json` and `checkpoint.json` from the printed local analysis directory into Evidence. Verify coverage against the explicitly selected checkpoint. In Replay, compare `demo.yaml` with `alternative.yaml` in sequential mode. Keep the observed execution column distinct from hypothetical policy continuation. In Verify, use the bundled `sensitive-transfer.json` in the extracted package's `examples` directory or open local `counterexample.json` to reproduce the counterexample. Log out and finish in the terminal.

The automated smoke uses the same native APIs and an isolated upstream. It tests the authorization, approval, restart, evidence, replay and verification behavior and independently counts actual upstream invocations. The browser tour is optional for smoke. The packaged Playwright suite checks actual rendered UI and session navigation.

## Retain, resume and clean up

`setup` validates and retains a fresh initialized fixture without sending a tool call. `smoke --keep` or `tour --keep` retains local diagnostics, including synthetic operator credentials, the database and signing identity. Omit `--keep` for automatic removal. Reports are written separately and survive normal cleanup.

After interruption, inspect the report. A report in `running` state indicates the process did not finish writing its summary. If a retained run has an evidence bundle, run `resume <run-name>` with the same synthetic archive and identity flags to verify the retained bundle offline. Resume does not open SQLite or resend calls. Keep a partially initialized or interrupted fixture local for diagnosis, then start a new run if it never reached evidence export. If the runner exits abruptly, its workstation observes the closed supervision pipe. A hard kill can still leave temporary state. Reconcile unknown effects before considering another call.

Run `python <preview-script> cleanup <run-name>` interactively for retained state. The script shows the exact path and asks you to type its deletion confirmation. Close the preview processes first. The command refuses a busy, unrelated or redirected workspace. Keep the extracted program and any retained evidence you still need until after cleanup, and remove the extracted directory and archive separately when permitted. A process killed while creating or removing the workspace marker can leave harmless files requiring manual inspection.

## Preview data and reporting

Use only the bundled synthetic resources. Never put real documents, external tools or production credentials in these commands. The runner exports JSON `writwell.preview-report/v1` and a Markdown summary. They contain package identity, platform, outcome categories, bounded check counts, verification statuses, cleanup state and a pseudonymous public-key fingerprint. By default they omit raw arguments, runtime paths, user information, process environments, cookies, operator credentials, private signing keys and tool logs. Commands print the same allowlisted JSON to stdout. There is no diagnostic ZIP or automatic upload.

The terminal diagnostic stream, retained database, full receipts and traces, local process files, private keys and operator data stay local. Review reports before sharing them because structured redaction cannot rule out every possible disclosure. Record feedback in a local copy of the provided template. Send nothing until an approved evaluator, private route, contact, retention rule and scope have been recorded.

## Operations for WW-PREVIEW-02 packages

Use the [candidate registry and offline verifier](candidates.md) from a trusted checkout before opening bundled tools. The updated package can generate [local diagnostics](diagnostics.md) from a retained run or a selected redacted report, then produce a [local issue draft](triage.md). These relative guides ship beside this file in new engineering packages.
