# CLI reference

Run `writwell --help` for the command groups. See the [project quickstart](../../README.md#run-the-real-gateway-demonstration) for a runnable real MCP workflow. The `gateway serve` and `gateway serve-http` commands proxy governed tool requests. `gateway inspect` performs schema discovery, which may start configured upstreams.

## Operator workstation

Run `writwell workstation serve --config <file> [--assets <path>] [--port 3217]` from a trusted local terminal. A packaged executable uses its adjacent workstation directory. Source-tree use defaults to frontend/dist, which comes from the frozen-lockfile build. The service prints a numeric IPv4 loopback URL and a one-use bootstrap code. Port zero requests an ephemeral port. Listen, configuration and asset errors produce a diagnostic and nonzero exit. Ctrl+C shuts down the workstation. Keep the MCP gateway running separately for live state and mutations.

For a supervised workstation, `workstation serve --lifetime stdin` shuts down the loopback service when its supervisor closes standard input. The default `--lifetime terminal` is intended for an interactive terminal.


`writwell workstation --help` lists the supported options. See [local launch](../workstation.md#launch) and the [operator API](operator-api.md).

## Durable state and evidence

| Command | Input and behavior |
| --- | --- |
| `storage init --config <path> [--capture-replay]` | Creates a new private state directory, initializes SQLite and enrolls an evidence signing identity. |
| `storage migrate --config <path> [--capture-replay]` | Opens an existing eligible M3 database offline and activates evidence transactionally. The signed marker identifies inherited history as unsigned. |
| `evidence key --config <path> [--out <path>]` | Prints the public key and its identity. Optionally writes a separate trusted-key file. |
| `evidence export --config <path> --out <bundle>` | Exports a consistent genesis-to-head bundle from the stopped gateway's database. |
| `evidence checkpoint --config <path> --out <checkpoint>` | Signs and exports the current head. Retain the file and trusted key separately. |
| `evidence verify --bundle <path> --trusted-key <path> [--checkpoint <path>] [--json]` | Verifies a portable bundle offline. A separate trusted key is required. |
| `evidence rotate-key` | Returns an explicit unsupported result. See the separate-chain transition procedure. |

Initialize the separate operator credential with `operator --config <path> init`. Existing authenticated status, approval and execution commands remain available. See the [authority reference](approval-authority.md) and [evidence format](evidence.md).

## Offline replay and verification

| Command | Input and behavior |
| --- | --- |
| `replay validate --bundle <path> --trusted-key <path> [--checkpoint <path>] [--json]` | Validates the signed input chain and optional anchor. |
| `replay baseline --bundle <path> --trusted-key <key>` with either `--contract <path>` or `--contract-set <path>` | Recomputes recorded decisions from a replay-captured bundle. Each evaluated context needs its original contract. Optional `--checkpoint <path>` and `--json` are supported. |
| `replay compare --bundle <path> --trusted-key <path> --contract <path> [--mode independent\|sequential] [--checkpoint <path>] [--json]` | Compares a compiled alternative contract. Independent mode is the default. |
| `verify scenario --scenario <path> [--json]` | Validates the finite scenario and reports its identity and bounds. |
| `verify check --scenario <path> [--max-depth <n>] [--max-states <n>] [--max-transitions <n>] [--out <path>] [--json]` | Explores the declared model. An optional output path saves a discovered counterexample. |
| `verify reproduce --counterexample <path> [--json]` | Rebuilds the stored trace with the same finite model and checks the reported violation. |

Outputs are created at new files and existing paths are refused. The offline analyzer uses only local artifacts. Full arguments and tool results are absent from the bundle. See [replay](replay.md) and [bounded verification](verification.md).

| Exit | Meaning for M4 commands |
| --- | --- |
| 0 | Requested action completed, available evidence verified, replay matched or compared, or no counterexample was found in the reported explored model. Check the structured coverage and search result. |
| 2 | Command or flag usage error. |
| 3 | Invalid or unsupported artifact or semantics at the command boundary, or a storage, input or output failure. |
| 4 | Incomplete trusted checkpoint coverage, inconclusive replay, or a state/transition resource limit. |
| 5 | Baseline decision mismatch or a discovered invariant counterexample. |

## Managed configuration

Use `writwell operator --config gateway.json registry` followed by `inspect`, `profile`, or the `server`, `policy` and `snapshot` commands listed in `operator --help`. `writwell storage provision --config new.json --from gateway.json` provisions a fresh isolated context from the currently selected default. See the [operational sequence](managed-configuration.md).

## Multi-context operations

The [M9 CLI guide](multi-context-authority.md#configure-or-inspect-an-isolated-synthetic-owner)
shows owner provisioning, confirmed context mutations, scoped operator login
and workstation startup commands. The context-check and context-reproduce
subcommands use a bounded declarative scenario and local artifacts. Exit 4
reports resource exhaustion and exit 5 reports a discovered counterexample.

## Offline deployment maintenance

Use `storage deployment preview|activate|rollback --config <base> --current <current> --candidate <proposed> --revision <revision>` for a managed HTTPS deployment. Activation and rollback require `--confirm`. Start the gateway with the selected file supplied using `--deployment <path>` after `--config`. See the [maintenance workflow](operational-maintenance.md).
