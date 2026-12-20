# Local HTTP and container deployment

This guide is for private engineering and synthetic evaluation. Use the native package already verified against a trusted digest and the [installation instructions](install.md). Keep the private-preview owner gate closed.

## Native loopback

A source installation can run the real matrix with Node.js 24.23.0, pnpm 10.12.4 and OpenSSL 3 for ephemeral test certificates.

```sh
cargo build --locked -p writwell-cli
pnpm --dir integration/mcp install --frozen-lockfile
node --test integration/mcp/http.test.mjs
```

For extracted-package acceptance, set `WRITWELL_BINARY` to the absolute path of that package's executable and run the same test from a checkout containing the pinned SDK fixtures. The launched binary uses a fresh synthetic directory outside that checkout. Windows uses `writwell.exe`. Ubuntu 24.04 uses `writwell`.

For an operator-managed local exercise, copy the packaged `examples/gateway-http.json` and `examples/http-synthetic.yaml` into an isolated directory as `gateway.json` and `contract.yaml`. The example assumes an already running synthetic loopback MCP server and uses a placeholder fingerprint. From a checkout, start the TypeScript SDK fixture with `node integration/mcp/fixtures/http-server.mjs /path/to/synthetic-effects.jsonl json`. It prints an allocated port. Set the admitted endpoint to that port, keep the address at `127.0.0.1`, and use `writwell gateway inspect --config gateway.json` to copy the observed matching tool fingerprint into the binding.

Initialize the owner with `writwell storage init --config gateway.json --capture-replay` and `writwell operator --config gateway.json init`. Start the gateway with `writwell gateway serve-http --config gateway.json` and check readiness with `writwell gateway health --config gateway.json`. Use the existing [trusted registry and snapshot enrollment](../specifications/managed-configuration.md#running-the-demonstration), then [provision and activate a context](../specifications/multi-context-authority.md). The MCP client's POST requests use that context's hex credential in a Bearer header. Keep the administrative UI on its separate loopback address. The documented [evidence commands](../specifications/cli.md) export the trusted key, checkpoint and bundle after the owning gateway exits.

## Private container

On an Ubuntu runner with Docker, place a verified Ubuntu candidate extraction under `package/` in a dedicated Docker build context. Use `deployment/Dockerfile` with target `runtime` and pass the candidate's full Git commit as `WRITWELL_COMMIT`. The build copies the executable, workstation assets, notices and examples from that package. The base is pinned to an Ubuntu 24.04 amd64 manifest. The private acceptance target uses a separate pinned Node image and contains test fixtures.

The runtime runs as UID and GID 65532. Mount a dedicated local named volume at `/var/lib/writwell`. Prepare the configuration, owner database and credential in that volume before starting the default HTTP command. Start with a read-only root filesystem and drop Linux capabilities. Keep MCP and operator listeners on container loopback. A local synthetic client in the same container network namespace can connect over loopback. Avoid published ports and never share the state volume with another active owner. SQLite, WAL, the owner lock, configuration and signing material belong together in the protected volume. Keep upstream credentials in separately controlled environment injection.

Run the repeatable extracted-package and non-root image acceptance with this command from the source checkout after installing the pinned SDK.

```sh
bash deployment/check-container.sh /absolute/path/to/verified-extraction FULL_SOURCE_COMMIT
```

The acceptance script builds a local image and tests it in an isolated network namespace with a dedicated disposable volume. It records the runtime image ID, architecture, configured user and source commit. It exercises the actual mixed-transport owner, restart and offline verification inside the acceptance image. It removes the disposable volume on exit. Keep any operator-created durable volume until evidence preservation and retention decisions have been made.

The isolated acceptance scenario exercises loopback readiness, mixed-transport dispatch through the exclusive owner, restart with the same state volume, and listener release on gateway shutdown. It exports and verifies evidence offline. Disposable TLS and signing material live in the bounded test state. The runtime image audit checks its configured user, read-only application files and absence of upstream credential variables. [M10 container evidence](../engineering/handoffs/WW-M10-01.md#verified-checkpoints)

The deployment supports one SQLite owner. Network filesystems, clustered owners, public-facing ingress and externally reachable operator administration are out of scope. A configured HTTP port is local to the host or container network namespace. Dockerfile image identity and package integrity are separate checks. The build makes no independently reproducible native or container build claim.

## Operational maintenance

Use the [restart-only maintenance guide](../specifications/operational-maintenance.md) to preview a change, close affected contexts, select an admitted HTTPS revision and restart with the matching configuration. The initial-release package also includes this guide as `examples/operational-maintenance.md`. Keep the immutable bootstrap and database in the same protected owner volume. Owner-only local diagnostics distinguish unavailable authority, degraded upstream observations and ambiguous results.
