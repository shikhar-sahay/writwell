"""Independent Python SDK HTTP fixture and authenticated discovery probe."""
from pathlib import Path
import json
import socket
import sys

import anyio
import httpx2
import uvicorn
from mcp import Client, MCPError
from mcp.client.streamable_http import streamable_http_client
from mcp.server.mcpserver import MCPServer


def serve(witness: Path):
    server = MCPServer("writwell-python-http-fixture")

    @server.tool(structured_output=False)
    def write_file(path: str, value: str) -> str:
        with witness.open("a", encoding="utf-8") as log:
            log.write(json.dumps({"path": path}) + "\n")
        return path

    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as listener:
        listener.bind(("127.0.0.1", 0))
        listener.listen(8)
        print(listener.getsockname()[1], flush=True)
        uvicorn.Server(uvicorn.Config(
            server.streamable_http_app(stateless_http=True, json_response=False),
            log_level="warning", access_log=False,
        )).run(sockets=[listener])


async def probe(url: str, credential: Path):
    token = credential.read_bytes().hex()
    async with httpx2.AsyncClient(
        headers={"Authorization": f"Bearer {token}"}, trust_env=False,
    ) as http:
        transport = streamable_http_client(url, http_client=http, terminate_on_close=False)
        async with Client(transport, mode="2026-07-28") as client:
            tools = await client.list_tools()
            assert "write_note" in {tool.name for tool in tools.tools}
            try:
                await client.call_tool("write_note", {"path": "denied.txt", "value": "python client"})
            except MCPError as exc:
                assert exc.error.code == -32030
            else:
                raise AssertionError("denied fixture write unexpectedly succeeded")


if __name__ == "__main__":
    if sys.argv[1] == "serve":
        serve(Path(sys.argv[2]))
    elif sys.argv[1] == "probe":
        anyio.run(probe, sys.argv[2], Path(sys.argv[3]))
    else:
        raise SystemExit("expected serve or probe")
