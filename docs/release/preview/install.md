# Frozen WW-RC-02 installation and verification

This page preserves the legacy demo for the frozen review. For the proposed WW-PREVIEW-02 engineering candidate, use the [evaluator start guide](evaluator-start.md).

**Purpose** Install the exact candidate on the approved host and verify its first run without a source checkout. The participant records platform, architecture, digest match and smoke result. The coordinator handles discrepancies through the approved private channel.

## Prerequisites

- Windows x86-64 uses the Microsoft Visual C++ v14 x64 runtime and Universal CRT. If a runtime DLL is missing, use the owner-approved setup for the Microsoft redistributable. [Microsoft runtime guidance](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist?view=msvc-170)
- Ubuntu 24.04 x86-64 uses glibc 2.39 and libgcc_s.so.1. Other architectures, older glibc and musl targets are outside the evaluated scope. [Ubuntu 24.04 release notes](https://documentation.ubuntu.com/release-notes/24.04/)
- The packaged local fixture and smoke use Python 3.13 and its standard library. Interactive use also needs a local browser and an approved MCP 2026-07-28 stdio tools client. The standalone smoke has a built-in test client. [Candidate installation requirements](../install.md) · [MCP compatibility](../../compatibility/mcp-matrix.md)

## Verify the inner package before extraction

The coordinator provides authorized access and confirms the expected digest separately through the agreed trusted channel. Use that trusted confirmation as well as the table. A checksum provided alongside an untrusted download gives no origin assurance. The GitHub download is a wrapper. Extract the **inner archive file** and adjacent checksum from it. The table contains the expected **inner archive** digests for binary source commit `40cd623695e8f3a7c3bb2cbad84549a7134fa4a9`. Later documentation revisions use this same candidate. A replacement binary requires a fresh verification cycle. The signed-build provenance gap is covered by the owner’s decision record.

| Artifact from [run 49557027452](https://github.com/shikhar-sahay/writwell/actions/runs/49557027452) | Inner archive and SHA-256 |
| --- | --- |
| Windows x86-64 artifact 16886654377 | `writwell-0.1.0-dev.0-40cd623695e8-windows-x86_64.zip` · `b306978f885eb03ac2faac1e4960c7b217ec4de32abc97faf80035f6f4976d7b` |
| Ubuntu x86-64 artifact 16886248197 | `writwell-0.1.0-dev.0-40cd623695e8-linux-x86_64.tar.gz` · `02e7f77d8f7c6ae955f3d2a72cb01dd26321742d7e29c5c4c4534081c037577e` |

Run the appropriate block from the directory containing the inner archive. Confirm the archive name and digest independently first.

```powershell
$archive = '.\writwell-0.1.0-dev.0-40cd623695e8-windows-x86_64.zip'
$expected = 'b306978f885eb03ac2faac1e4960c7b217ec4de32abc97faf80035f6f4976d7b'
$actual = (Get-FileHash -LiteralPath $archive -Algorithm SHA256 -ErrorAction Stop).Hash
if ($actual -ne $expected) { throw 'Candidate checksum mismatch' }
if (Test-Path -LiteralPath .\writwell-preview) { throw 'Choose an unused installation directory' }
Expand-Archive -LiteralPath $archive -DestinationPath .\writwell-preview -ErrorAction Stop
Set-Location -LiteralPath .\writwell-preview
.\writwell.exe --version
if ($LASTEXITCODE -ne 0) { throw 'Candidate could not start' }
python examples/demo.py --smoke
if ($LASTEXITCODE -ne 0) { throw 'Candidate smoke failed' }
```

```sh
archive='writwell-0.1.0-dev.0-40cd623695e8-linux-x86_64.tar.gz'
expected='02e7f77d8f7c6ae955f3d2a72cb01dd26321742d7e29c5c4c4534081c037577e'
printf '%s  %s\n' "$expected" "$archive" | sha256sum --check &&
  mkdir writwell-preview &&
  tar -xzf "$archive" -C writwell-preview &&
  cd writwell-preview &&
  ./writwell --version &&
  python3 examples/demo.py --smoke
```

Use a Python 3.13 interpreter for the smoke command, substituting the confirmed interpreter path if its launcher name differs. Keep the executable next to the included workstation assets. Confirm `writwell 0.1.0-dev.0` and compare `MANIFEST.json` and `BUILD.txt` to the reviewed commit and platform. Preserve `notices/dependencies.json` and the notice files. A successful smoke reports nine verified receipts, three matching decisions, a depth-two counterexample and equal before/after upstream counts.

## Troubleshoot and remove

Stop if the digest disagrees, the runtime reports a missing DLL or glibc symbol, the client uses legacy initialization, or the smoke exits unsuccessfully. Record the exact version, platform, step and redacted error. Repair the documented platform or client prerequisite through the coordinator, then use a new disposable directory to retry. The workstation serves a numeric IPv4 loopback URL. Use the printed address, take the one-use code only from your own terminal, and keep the host local and trusted.

Exit the MCP client and stop the workstation. Remove only the specific preview installation and your separately named synthetic working directory after confirming nothing is running and any approved evidence records are retained. The standalone smoke cleans up its working state itself. If an action’s outcome is uncertain, record it and check the fixture effect before the coordinator authorizes any additional action. [Canonical shutdown guidance](../install.md#shutdown-and-data)

Completion requires a digest match, correct version and identity, and a passing smoke. Continue with the [guided evaluation](evaluate.md) only inside the approved scope.

Engineering preview packages that include the doctor, automated smoke and browser tour have a separate [toolkit guide](toolkit.md). Follow the instructions for the exact archive selected by the owner.
