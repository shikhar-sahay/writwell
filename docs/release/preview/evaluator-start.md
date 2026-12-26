# Private preview evaluator start

Use this guide for the frozen M11 candidate selected for WW-EVAL-01. External access requires the owner's recorded approval for your platform and exact archive. The coordinator provides the approved handoff and your candidate values. [Owner decision package](m11-evaluation-decision.md) The exercise observes authorization and evidence for tools mediated by the configured local MCP gateway. Direct tool access, arbitrary applications and host confinement are outside its scope. The [expected results](expected-results.md) describe what each check establishes.

## Before starting

- Use Windows x86-64 with the Microsoft Visual C++ v14 x64 runtime and Universal CRT, or Ubuntu 24.04 x86-64 with glibc 2.39 and `libgcc_s.so.1`. Confirm Python 3.13 or later with `python --version` on Windows or `python3.13 --version` on Ubuntu. Use a trusted local install for prerequisites.
- Use a local browser you control for the workstation tour. The packaged client and fixture supply MCP 2026-07-28 stdio tools. The steps below require no developer checkout, additional MCP client, remote account or model service.
- Start in a new writable evaluation directory. Place the **inner** platform archive there. Obtain the full expected commit and SHA-256 through the separately agreed trusted channel. If the coordinator delivers a hosting wrapper, ask for the inner archive rather than comparing the wrapper hash to the package hash.
- Obtain a separate integrity-checked `trusted/` folder through the approved trusted channel. It contains `candidate_registry.py`, `candidate_archive.py`, `preview_package.py`, and the selected [M11 registry snapshot](ww-m11-01-verified.json), saved as `registry.json`. The coordinator supplies all four files through the trusted channel. This procedure requires no repository account or CI access. Confirm those verification inputs before running them. The runbook specifies the coordinator's staging procedure. Keep verifier inputs independent of the archive under test.
- Use only generated synthetic notes and the bundled policy. Keep the workstation on the printed numeric loopback address. Decline real identity, external service or production-tool prompts.

Set the four values below from the independently received candidate record before running either checklist. Confirm the archive filename and platform and stop on any disagreement. An empty value or mismatch stops verification before extraction. The verification output separates archive integrity, manifest consistency, CI recording, signed attestation and owner authorization. Signed attestations were unavailable and independent native rebuild reproducibility is unestablished.

## Windows PowerShell

Replace the placeholders in PowerShell, then run the checklist from the new evaluation directory.

```powershell
$env:WW_PREVIEW_ARCHIVE = '<exact Windows ZIP filename>'
$env:WW_PREVIEW_SHA256 = '<independently received archive SHA-256>'
$env:WW_PREVIEW_SOURCE = '<full source commit>'
$env:WW_PREVIEW_CANDIDATE = '<Windows candidate ID>'
```

```powershell
# rehearsal: start
if (-not ($env:WW_PREVIEW_ARCHIVE -and $env:WW_PREVIEW_CANDIDATE -and
    $env:WW_PREVIEW_SHA256 -cmatch '^[a-f0-9]{64}$' -and $env:WW_PREVIEW_SOURCE -cmatch '^[a-f0-9]{40}$')) {
    throw 'Set all four candidate values from the independently received record'
}
$archive = (Resolve-Path -LiteralPath $env:WW_PREVIEW_ARCHIVE -ErrorAction Stop).Path
$expected = $env:WW_PREVIEW_SHA256
$commit = $env:WW_PREVIEW_SOURCE
if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256 -ErrorAction Stop).Hash.ToLowerInvariant() -ne $expected) {
    throw 'Candidate checksum mismatch'
}
python ./trusted/candidate_registry.py --registry ./trusted/registry.json --json verify $env:WW_PREVIEW_CANDIDATE $archive --commit $commit
if ($LASTEXITCODE -ne 0) { throw 'Offline candidate verification failed' }
New-Item -ItemType Directory -Path ./installed -ErrorAction Stop | Out-Null
Expand-Archive -LiteralPath $archive -DestinationPath ./installed -ErrorAction Stop
$preview = './installed/examples/preview.py'
$flags = @('--synthetic', '--archive', $archive, '--commit', $commit, '--sha256', $expected)
python $preview doctor @flags --report-dir ./doctor-report
if ($LASTEXITCODE -ne 0) { throw 'Preview doctor failed' }
python $preview setup @flags --report-dir ./setup-report
if ($LASTEXITCODE -ne 0) { throw 'Preview setup failed' }
python $preview smoke @flags --report-dir ./smoke-report
if ($LASTEXITCODE -ne 0) { throw 'Preview smoke failed' }
```

## Ubuntu shell

Replace the placeholders in a POSIX shell, then run the checklist from the new evaluation directory. If pasted interactively, `exit 1` ends that shell.

```sh
export WW_PREVIEW_ARCHIVE='<exact Ubuntu tar.gz filename>'
export WW_PREVIEW_SHA256='<independently received archive SHA-256>'
export WW_PREVIEW_SOURCE='<full source commit>'
export WW_PREVIEW_CANDIDATE='<Ubuntu candidate ID>'
```

```sh
# rehearsal: start
for setting in "${WW_PREVIEW_ARCHIVE:-}" "${WW_PREVIEW_SHA256:-}" "${WW_PREVIEW_SOURCE:-}" "${WW_PREVIEW_CANDIDATE:-}"; do
    if [ -z "$setting" ]; then printf '%s\n' 'Set all four candidate values' >&2; exit 1; fi
done
archive="$(realpath -- "$WW_PREVIEW_ARCHIVE")" || exit 1
expected="$WW_PREVIEW_SHA256"
commit="$WW_PREVIEW_SOURCE"
printf '%s  %s\n' "$expected" "$archive" | sha256sum --check || exit 1
python3.13 ./trusted/candidate_registry.py --registry ./trusted/registry.json --json verify "$WW_PREVIEW_CANDIDATE" "$archive" --commit "$commit" || exit 1
mkdir ./installed && tar -xzf "$archive" -C ./installed || exit 1
preview=./installed/examples/preview.py
python3.13 "$preview" doctor --synthetic --archive "$archive" --commit "$commit" --sha256 "$expected" --report-dir ./doctor-report || exit 1
python3.13 "$preview" setup --synthetic --archive "$archive" --commit "$commit" --sha256 "$expected" --report-dir ./setup-report || exit 1
python3.13 "$preview" smoke --synthetic --archive "$archive" --commit "$commit" --sha256 "$expected" --report-dir ./smoke-report || exit 1
```

Doctor checks the prerequisites, archive and extracted files, then runs fixture discovery without dispatch. Browser detection is advisory. Setup retains one prepared synthetic workspace and dispatches no tool call. Save only the run name from its **Local only** terminal message for cleanup. Smoke creates a separate workspace, performs the real synthetic checks and reports whether that workspace was removed. Choose unused report directories when repeating a command.

Continue with the [operator tour, diagnostic and cleanup procedure](evaluator-session.md). Use the [private support playbook](support-playbook.md) when a step fails.
