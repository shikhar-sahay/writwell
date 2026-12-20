# MCP interoperability

For the M10 transport matrix, see [Streamable HTTP and local deployment](../release/http-deployment.md). M0–M9 results below retain their original configurations.

Writwell supports the 2026-07-28 stdio tools subset. Discovery and supported tool requests carry protocol version and client capabilities. The gateway rejects unsupported revisions and legacy initialization. The [normative base protocol](https://modelcontextprotocol.io/specification/2026-07-28/basic) and the [implemented wire surface](../specifications/mcp-integration.md) define the comparison.

| Downstream client | Upstream server | Tested behavior | Evidence |
| --- | --- | --- | --- |
| Official TypeScript client 2.4.0 | Official TypeScript server 2.4.0 with Zod 4.6.6 | Discovery, real allow and deny, malformed arguments, bounded parallel submissions, timeout, cancellation and restart | `integration/mcp/demo.test.mjs` and the browser suite |
| Official TypeScript client 2.4.0 | Official filesystem server 2.4.2 | Real allowed write to a disposable directory and absence of the denied file | `integration/mcp/demo.test.mjs` |
| Official Python client 2.2.0 | Independently maintained official Python server 2.2.0 | Modern auto-discovery and pinned restart, real read, malformed argument rejection, blocked transfer after a confidential read, explicit legacy rejection | `integration/mcp/python_interop.py`, Windows local and Linux hosted passes |
| JSON-RPC test driver | Self-contained standard-library fixture | From a verified package in a separate working directory, allowed and denied file creation, anchored evidence, replay and bounded reproduction | `examples/demo.py --smoke` from the package |

The Python fixture logged one read and zero transfers. The transfer destination file stayed absent before and after restart. The Python SDK wraps failed legacy initialization in an AnyIO exception group and the underlying error code was `-32601`. The tests use Python 3.13.5 and the exact versions in the [requirements lock](../../integration/mcp/python-requirements.txt). [Python SDK release](https://github.com/modelcontextprotocol/python-sdk/releases/tag/v2.2.0)

```sh
python -m venv target/python-interop
target/python-interop/bin/python -m pip install --only-binary :all: -r integration/mcp/python-requirements.txt
target/python-interop/bin/python integration/mcp/python_interop.py
```

On Windows use `target\python-interop\Scripts\python.exe` for both commands. Build the CLI before running the fixture. The suite uses a deterministic client and synthetic files. Configure a modern agent client to launch `writwell gateway serve --config <absolute-config>` as its stdio tool server, separately from the workstation. HTTP MCP, resources, prompts, subscriptions, arbitrary extensions and older lifecycle negotiation are outside this delivery.

M7 workflow mode retains the same MCP 2026-07-28 stdio surface. It binds one configured session for the connection, with no client workflow selector. [Workflow security model](../specifications/workflow-security-model.md)

## M10 Streamable HTTP

The supported MCP version is `2026-07-28`. HTTP ingress uses authenticated sessionless POST requests and JSON replies. HTTP upstreams can return JSON or bounded request-scoped SSE. The version and method headers must agree with the request. Initialization, legacy sessions, resumed streams and arbitrary resources are outside this surface. [Transport specification](../specifications/streamable-http.md)

| Ingress | Upstream | Observed synthetic operation |
| --- | --- | --- |
| Stdio | Stdio | Authorized local write under the context owner |
| Stdio | HTTP | Write to a TLS-admitted endpoint after independent catalog and schema validation |
| HTTP | Stdio | Scoped challenge, approval and one accepted resubmission to a local writer |
| HTTP | HTTP | Authenticated remote write with a bounded SSE response |

The workflow checks discovery and schema pins, scoped authentication, denial without effect, authority reuse, signed receipts, response-loss uncertainty and restart. It exercises TypeScript SDK 2.4.0 and pinned Python MCP 2.2.0 client and server combinations. [M10 evidence](../engineering/handoffs/WW-M10-01.md#verified-checkpoints)

## Managed server inventory

Managed configuration retains MCP 2026-07-28 and stdio. Synthetic acceptance uses three distinct configured processes and overlapping tool names pinned by stable server ID. Existing TypeScript and Python interoperable surfaces are unchanged. See [managed configuration](../specifications/managed-configuration.md).

## Scoped MCP requests

For opted-in M9 profiles, the gateway adds the local session capability field
described in the [context authority specification](../specifications/multi-context-authority.md).
The upstream MCP protocol remains 2026-07-28. The mediated connector must
supply the capability under the exact supported metadata field.

## M11 maintenance acceptance

M11 retains the M10 MCP 2026-07-28 tools surface and independent TypeScript and Python clients and servers. The supported restart-only maintenance workflow changes HTTPS credential references or an explicit CA at the existing admitted endpoint. Affected contexts must close before selection. HTTP pooling, live trust migration and extra optional MCP methods are outside this scope. [Operational maintenance](../specifications/operational-maintenance.md) · [M11 acceptance](../engineering/handoffs/WW-M11-01.md)
