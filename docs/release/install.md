# Install an internal release candidate

Writwell candidates contain the CLI, built workstation and dependency notices. Windows x86_64 uses a ZIP. Linux x86_64 uses a tar.gz archive built and exercised on Ubuntu 24.04. Other Linux distributions and Windows architectures require separate compatibility testing. Select the archive for the exact reviewed source commit and obtain the expected digest through a separate trusted channel. The [candidate registry](preview/candidates.md) identifies the matching engineering records. Runtime use needs the candidate executable, compatible OS libraries and an independently supplied configured upstream. The included synthetic demonstration uses Python 3.13 and the standard library. Cargo, pnpm and a source checkout are unnecessary for running the package.

## Native prerequisites

- The Windows x86_64 CLI imports the Microsoft Visual C++ v14 runtime (VCRUNTIME140.dll) and Windows Universal CRT libraries. If the required runtime is missing, install the supported x64 redistributable using your organization’s approved setup. Visual Studio build tools are unnecessary on the target. [Microsoft redistributable documentation](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist?view=msvc-170)
- The Ubuntu 24.04 x86_64 CLI uses the distribution’s glibc loader and runtime, including GLIBC_2.39 symbols, and libgcc_s.so.1. Use an Ubuntu 24.04 x86_64 environment. Older or musl-based environments lack the tested runtime.

## Verify and extract

Obtain the archive through the authorized private channel and use the independently supplied SHA-256 expected for that archive. Substitute the exact filename and verify the digest before extraction. The SHA-256 establishes integrity relative to that trusted copy. For a checkout-based verification of every manifest entry and a fresh extraction directory, use the [candidate verifier](packaging.md).

```powershell
$archive = '.\writwell-<identity>.zip'
$expected = '<64-character SHA-256 from the trusted channel>'
if ((Get-FileHash -Algorithm SHA256 -LiteralPath $archive).Hash -ne $expected) {
    throw 'Candidate checksum mismatch'
}
if (Test-Path -LiteralPath .\writwell) { throw 'Choose an unused extraction directory' }
Expand-Archive -LiteralPath $archive -DestinationPath .\writwell
.\writwell\writwell.exe --version
```

```sh
archive='writwell-<identity>.tar.gz'
expected='<64-character SHA-256 from the trusted channel>'
printf '%s  %s\n' "$expected" "$archive" | sha256sum --check &&
  mkdir writwell &&
  tar -xzf "$archive" -C writwell &&
  ./writwell/writwell --version
```

Use the exact local filename in place of the placeholder. Keep the executable beside the extracted `workstation` directory. Review `MANIFEST.json`, `BUILD.txt`, and `notices/dependencies.json` for identity, target and included files.

## Run the isolated demonstration

Run `python examples/demo.py --smoke` from the extracted package to initialize synthetic state, issue real allowed and denied MCP operations through the packaged gateway, and verify signed evidence, replay and a reproducible counterexample. The command uses a fresh temporary workspace and cleans it up on exit. The Python process is the synthetic upstream and the demo uses only its standard library. The packaged workstation needs a local browser for interactive use. Playwright, Node and pnpm are inputs to the engineering acceptance suite.

For an interactive browser, run `python examples/demo.py --setup <new-directory>` with an unused path. It prints the generated configuration path. Configure a 2026-07-28 MCP client to launch the packaged binary with `gateway serve --config <absolute-config>` over stdio. In a separate local terminal run `writwell workstation serve --config <absolute-config>` from any directory using the executable's absolute path. Open the printed numeric loopback URL and enter the one-use terminal code. The synthetic `write_note` accepts a `path` and `value`. Try `allowed.txt`, `denied.txt`, or `approval.txt`. After reviewing the last one in the browser, resubmit the exact call.

M10 packages include a local [HTTP deployment guide](http-deployment.md) and an example configuration. Historical stdio packages retain their previously verified contents.

## Shutdown and data

Stop the MCP client and use Ctrl+C in the workstation terminal. The demo writes only to its generated directory. Keep that directory if you need the session, private signing identity or evidence. To remove the temporary demo, delete the exact directory you supplied after shutdown. Uninstall by removing the extracted application files. Maintain independently retained trusted public keys and checkpoints. Plan backups and supported storage migrations before replacing real runtime state. Restore testing must take account of externally retained checkpoints and uncertain execution outcomes. Inspect the execution record and independently check the upstream side effect before deciding whether to submit a new request after an ambiguous interruption.
