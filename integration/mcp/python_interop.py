"""Exercise the independently maintained Python MCP SDK on both sides of Writwell."""
import importlib.metadata
import json
import os
import site
import subprocess
import sys
import sysconfig
import tempfile
from pathlib import Path

# The gateway launches the resolved base executable. Supply this fixture's pinned site explicitly.
if len(sys.argv) == 3 and sys.argv[1] == "--serve":
    site.addsitedir(sys.argv[2])

import anyio
from mcp import Client, MCPError, StdioServerParameters
from mcp.server.mcpserver import MCPServer

ENTRY = Path(__file__).resolve()
REVISION = "2026-07-28"
CONTRACT = """api_version: writwell.aec/v1alpha1
id: independent-sdk
revision: 1
objective: Read a private synthetic note and prevent a public transfer.
permissions:
  - {server: python-sdk, tool: read_note, action: read, resource: private.txt}
  - {server: python-sdk, tool: receive_note, action: transfer, resource: public.txt}
denials: []
approvals: []
session:
  max_dispatches: 2
information_flow:
  destinations:
    public-drop: public
"""


def serve():
    app = MCPServer("writwell-independent-python", instructions="Isolated fixture")
    root = Path.cwd()

    def log(operation):
        with (root / "invocations.jsonl").open("a", encoding="utf-8") as handle:
            handle.write(json.dumps({"operation": operation}) + "\n")

    @app.tool(structured_output=False)
    def read_note(path: str) -> str:
        if path != "private.txt":
            raise ValueError("resource outside test fixture")
        log("read")
        return (root / path).read_text(encoding="utf-8")

    @app.tool(structured_output=False)
    def receive_note(path: str, value: str) -> str:
        if path != "public.txt":
            raise ValueError("resource outside test fixture")
        log("transfer")
        (root / path).write_text(value, encoding="utf-8")
        return "stored"

    app.run(transport="stdio")


def prepare(root, binary):
    template = json.loads((ENTRY.parent / "fixtures/gateway.json").read_text(encoding="utf-8"))
    template["upstreams"][0].update({
        "id": "python-sdk", "executable": str(Path(sys._base_executable).resolve()),
        "args": ["-u", str(ENTRY), "--serve", sysconfig.get_paths()["purelib"]], "working_directory": str(root),
        "inherit_environment": ["SystemRoot"] if sys.platform == "win32" else [],
    })
    template["limits"]["startup_ms"] = 20_000
    template["limits"]["request_ms"] = 12_000
    template["bindings"] = []
    for alias, tool, action, flow in [
        ("read_private", "read_note", "read", {"kind": "local", "classification": "confidential"}),
        ("transfer_public", "receive_note", "transfer", {
            "kind": "transfer", "classification": "public", "destination": "public-drop",
        }),
    ]:
        template["bindings"].append({"name": alias, "server": "python-sdk", "tool": tool,
                                     "action": action, "resource_argument": "path",
                                     "flow": flow, "fingerprint": "0" * 64})
    (root / "contract.yaml").write_text(CONTRACT, encoding="utf-8")
    (root / "private.txt").write_text("fictional draft résumé", encoding="utf-8")
    config = root / "gateway.json"

    def run(*args):
        return subprocess.check_output([binary, *args], cwd=root, encoding="utf-8", timeout=25)

    config.write_text(json.dumps(template), encoding="utf-8")
    run("gateway", "validate", "--config", config)
    catalog = json.loads(run("gateway", "inspect", "--config", config))["tools"]
    pins = {tool["tool"]: tool["fingerprint"] for tool in catalog}
    assert sorted(pins) == ["read_note", "receive_note"]
    for binding in template["bindings"]:
        binding["fingerprint"] = pins[binding["tool"]]
    config.write_text(json.dumps(template), encoding="utf-8")
    run("storage", "init", "--config", config, "--capture-replay")
    run("operator", "--config", config, "init")
    return config


async def require_error(client, name, arguments, code):
    try:
        await client.call_tool(name, arguments)
    except MCPError as error:
        assert error.error.code == code, error
    else:
        raise AssertionError(f"{name} should return protocol error {code}")


async def check(binary):
    assert importlib.metadata.version("mcp") == "2.2.0"
    with tempfile.TemporaryDirectory(prefix="writwell-python-interop-") as temporary:
        root = Path(temporary)
        config = prepare(root, binary)
        server = StdioServerParameters(
            command=str(binary), args=["gateway", "serve", "--config", str(config)], cwd=str(root)
        )
        with anyio.fail_after(45):
            async with Client(server, mode="auto") as client:
                assert client.protocol_version == REVISION
                listed = await client.list_tools()
                assert sorted(tool.name for tool in listed.tools) == ["read_private", "transfer_public"]
                await require_error(client, "read_private", {"path": 1}, -32602)
                result = await client.call_tool("read_private", {"path": "private.txt"})
                text = result.content[0].text
                assert text == "fictional draft résumé"
                counter = root / "invocations.jsonl"
                before = len(counter.read_text().splitlines())
                assert before == 1
                await require_error(client, "transfer_public", {"path": "public.txt", "value": text}, -32030)
                assert not (root / "public.txt").exists()
                assert len(counter.read_text().splitlines()) == before
            async with Client(server, mode=REVISION) as restarted:
                await require_error(restarted, "transfer_public", {"path": "public.txt", "value": text}, -32030)
                assert len(counter.read_text().splitlines()) == before
            try:
                async with Client(server, mode="legacy"):
                    raise AssertionError("legacy discovery succeeded")
            except* MCPError as errors:
                pending = [errors]
                while pending:
                    error = pending.pop()
                    if isinstance(error, BaseExceptionGroup):
                        pending.extend(error.exceptions)
                    else:
                        assert error.error.code == -32601, error
            assert len(counter.read_text().splitlines()) == before
            assert not (root / "public.txt").exists()
        print(json.dumps({"sdk": "mcp 2.2.0", "protocol": REVISION, "os": sys.platform,
                          "discovery": "modern", "legacy": "unsupported", "upstream_before": before,
                          "upstream_after": before, "prohibited_file": False, "restart": "durable"}))


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--serve":
        serve()
    else:
        path = os.environ.get("WRITWELL_BINARY")
        if not path:
            name = "writwell.exe" if sys.platform == "win32" else "writwell"
            path = ENTRY.parent.parent.parent / "target" / "debug" / name
        anyio.run(check, Path(path).resolve())
