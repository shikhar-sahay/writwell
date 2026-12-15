# Install an internal release candidate

Writwell candidates contain the CLI, built workstation and dependency notices. Windows x86_64 uses a ZIP. Linux x86_64 uses a tar.gz archive built on the stated CI runner. Choose the archive and checksum from the same trusted private CI run. Runtime use needs the candidate executable, compatible OS libraries and an independently supplied configured upstream. The included synthetic demonstration uses Python 3.13 and the standard library. Cargo, pnpm and a source checkout are unnecessary for running the package.

## Verify and extract

Compare the printed digest to the trusted matching `.sha256` file before extraction. The checksum establishes integrity relative to your trusted copy. A digest delivered alongside an untrusted archive provides no origin authentication.

```powershell
Get-FileHash -Algorithm SHA256 .\writwell-*.zip
Expand-Archive -Path .\writwell-<identity>.zip -DestinationPath .\writwell
.\writwell\writwell.exe --version
```

```sh
sha256sum -c writwell-<identity>.tar.gz.sha256
mkdir writwell
tar -xzf writwell-<identity>.tar.gz -C writwell
./writwell/writwell --version
```

Use the exact local filename in place of the placeholder. Keep the executable beside the extracted `workstation` directory. Review `MANIFEST.json`, `BUILD.txt`, and `notices/dependencies.json` for identity, target and included files.

## Run the isolated demonstration

Run `python examples/demo.py --smoke` from the extracted package to initialize synthetic state, issue real allowed and denied MCP operations through the packaged gateway, and verify signed evidence, replay and a reproducible counterexample. The command uses a fresh temporary workspace and cleans it up on exit.

For an interactive browser, run `python examples/demo.py --setup <new-directory>` with an unused path. It prints the generated configuration path. Configure a 2026-07-28 MCP client to launch the packaged binary with `gateway serve --config <absolute-config>` over stdio. In a separate local terminal run `writwell workstation serve --config <absolute-config>` from any directory using the executable's absolute path. Open the printed numeric loopback URL and enter the one-use terminal code. The synthetic `write_note` accepts a `path` and `value`. Try `allowed.txt`, `denied.txt`, or `approval.txt`. After reviewing the last one in the browser, resubmit the exact call.

## Shutdown and data

Stop the MCP client and use Ctrl+C in the workstation terminal. The demo writes only to its generated directory. Keep that directory if you need the session, private signing identity or evidence. To remove the temporary demo, delete the exact directory you supplied after shutdown. Uninstall by removing the extracted application files. Maintain independently retained trusted public keys and checkpoints. Plan backups and supported storage migrations before replacing real runtime state. Restore testing must take account of externally retained checkpoints and uncertain execution outcomes.
