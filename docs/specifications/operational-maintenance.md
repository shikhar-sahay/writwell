# Operational maintenance

Operators can inspect the live gateway with `writwell operator --config gateway.json status` or through the authenticated owner workstation. The status distinguishes timestamped upstream observations and process-lifetime counters from durable accounting, approvals and signed evidence. An upstream observation can age without another request. A disconnected workstation has no current gateway state. Scoped operators retain only their authorized context and request views.

## Readiness and failures

The gateway opens and verifies exclusive SQLite state and its signing identity before upstream discovery. Stdio becomes ready after startup. HTTP readiness also requires the configured loopback listener. For a managed owner, a failed upstream leaves that connection unavailable while the verified owner can serve unaffected connections. If the owner detects a failed outcome commit, it quarantines dispatch. Graceful shutdown drains and closes owned resources. The HTTP health endpoint is a loopback liveness and readiness signal. It carries no operator diagnostics and invokes no governed tools.

When configuration enables outcome logging, the gateway writes bounded operational events to stderr. The owner status keeps the most recent 32 events and fixed categories for the current process. Attempt duration covers the upstream dispatch exchange and excludes the subsequent outcome commit. Restart creates fresh counters. Durable approvals, budgets, events and evidence remain in SQLite. A timeout or lost response can follow an external effect. Inspect the committed record and reconcile that effect before taking any further action.

For a synthetic preview run, save owner status locally and select it explicitly alongside an existing synthetic report.

```text
writwell operator --config gateway.json status > owner-status.json
python examples/preview.py diagnose --report preview-report.json --runtime-status owner-status.json --output support
```

Use UTF-8 for command redirection on Windows. The support output projects only known categories, bounded counts, elapsed seconds and deployment mode from owner status. Candidate identity comes from the synthetic preview report. Review JSON and Markdown before manual sharing through an authorized channel. Keep raw owner status, SQLite state, signing keys, credentials and local process logs private.

## Restart-only HTTPS maintenance

Keep the trusted bootstrap configuration and original SQLite database. Prepare a complete candidate configuration with identical policy, bindings, local executables, limits, listeners and authority settings. Only an existing HTTPS upstream can change. Keep the same destination, transport, credential presence and TLS trust mode. A new credential reference uses a larger revision when activating. An explicit CA can be replaced with another explicit CA. Platform roots, endpoint migration and loopback fixtures are outside this maintenance command.

While the original gateway runs, use the owner registry to admit and validate the candidate server revision and record the candidate snapshot. Validation performs MCP discovery against the configured endpoint. It sends no tool calls. Coordinate the upstream change so the replacement TLS chain and credential are available for discovery. Never place a bearer value in the configuration. Supply it through the named local `WRITWELL_UPSTREAM_*` environment reference. Keep the bootstrap, current and proposed files in a trusted directory and retain the bootstrap for durable identity verification.

Stop the gateway and allow it to release ownership. Use the current registry revision and compare the replacement to the config currently selected for launch.

```text
writwell storage deployment preview --config gateway.json --current gateway.json --candidate replacement.json --revision N
writwell storage deployment activate --config gateway.json --current gateway.json --candidate replacement.json --revision N --confirm
writwell gateway serve-http --config gateway.json --deployment replacement.json
```

Replace `N` with the actual registry revision. Preview checks structure, admitted inventory, locally available credentials and CA configuration under the exclusive owner lock. It reports affected connections and blocking contexts. The commit checks replacement discovery and the current revision again. Preview lists affected unexpired contexts. Inspect their workflows in the owner context view, then terminate or revoke the affected contexts before activation. Contexts whose snapshots contain no changed server revision keep their bindings. The current enrollment model binds the full deployment server set, so a normal HTTPS maintenance change affects all unexpired contexts on that deployment. The signed deployment event selects the future context snapshot without rebinding existing contexts. Failed or interrupted pre-commit changes leave the previous selection in effect. After a committed change, the gateway requires the exact selected configuration. Each launch establishes a fresh transport generation. Recover unknown outcomes through normal gateway startup without redispatch.

To restore a compatible previously selected deployment, stop the gateway and run the same command with `rollback`, the currently selected file as `--current` and the previously selected file as `--candidate`. Restoration requires current discovery with still-valid trust and credentials. Start with the selected file using `--deployment`, or use the bootstrap alone when it is selected again. Rollback appends a signed administrative event. It leaves existing context bindings, confirmed revocations, consumed approvals, budgets, confidentiality, evidence and external effects intact.

See the [Streamable HTTP specification](streamable-http.md), [deployment instructions](../release/http-deployment.md), and [threat model](../security/threat-model.md).
