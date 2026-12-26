"""Create or check an isolated package installation using Python's standard library."""
import argparse
import hashlib
import json
import queue
import subprocess
import sys
import tempfile
import threading
from pathlib import Path

VERSION = "2026-07-28"
APP = Path(__file__).resolve().parent.parent
SCHEMA = {
    "type": "object", "additionalProperties": False, "required": ["path", "value"],
    "properties": {"path": {"type": "string", "minLength": 1, "maxLength": 64},
                   "value": {"type": "string", "minLength": 1, "maxLength": 64}},
}
CONTRACT = """api_version: writwell.aec/v1alpha1
id: candidate-demo
revision: 1
objective: Exercise the packaged gateway in an isolated workspace.
permissions:
  - {server: fixture, tool: write_file, action: write, resource: allowed.txt}
  - {server: fixture, tool: write_file, action: write, resource: approval.txt}
  - {server: fixture, tool: write_file, action: write, resource: second.txt}
denials:
  - {server: fixture, tool: write_file, action: write, resource: denied.txt}
approvals:
  - {server: fixture, tool: write_file, action: write, resource: approval.txt}
session:
  max_dispatches: 3
"""


def fixture(preview=False):
    permitted = {"allowed.txt", "denied.txt", "approval.txt", "second.txt"}
    if preview:
        permitted |= {"interrupt.txt", "export.txt"}
    for line in iter(lambda: sys.stdin.buffer.readline(8193), b""):
        if len(line) > 8192:
            raise ValueError("fixture frame limit")
        request = json.loads(line)
        method = request["method"]
        if method == "server/discover":
            result = {"supportedVersions": [VERSION], "capabilities": {"tools": {}},
                      "cacheScope": "private", "ttlMs": 0}
        elif method == "tools/list":
            result = {"tools": [{"name": "write_file", "inputSchema": SCHEMA}],
                      "cacheScope": "private", "ttlMs": 0}
        elif method == "tools/call":
            args = request["params"]["arguments"]
            if args["path"] not in permitted:
                raise ValueError("resource outside candidate fixture")
            with Path("invocations.jsonl").open("a", encoding="utf-8") as log:
                log.write(json.dumps({"path": args["path"]}) + "\n")
            with Path(args["path"]).open("x", encoding="utf-8") as output:
                output.write(args["value"])
            if preview and args["path"] == "interrupt.txt":
                # Disconnection releases this fixture after an observed synthetic effect.
                sys.stdin.buffer.read(1)
                return
            result = {"content": [{"type": "text", "text": f"wrote {args['path']}"}]}
        else:
            raise ValueError("unsupported fixture request")
        print(json.dumps({"jsonrpc": "2.0", "id": request["id"],
                          "result": {"resultType": "complete", **result}}), flush=True)


def binary():
    return APP / ("writwell.exe" if sys.platform == "win32" else "writwell")


def run(root, *args, expected=0):
    command = subprocess.run([binary(), *map(str, args)], cwd=root, capture_output=True,
                             encoding="utf-8", timeout=30, check=False)
    if command.returncode != expected:
        raise RuntimeError(f"candidate command {args[0]} exited {command.returncode}: {command.stderr}")
    return command.stdout


def provision(root, *, preview=False, command=run, pin_fixture=False):
    root.mkdir(parents=True, exist_ok=False)
    contract = CONTRACT
    if preview:
        contract = contract.replace(
            "denials:",
            "  - {server: fixture, tool: write_file, action: write, resource: interrupt.txt}\n"
            "  - {server: fixture, tool: write_file, action: export, resource: export.txt}\n"
            "denials:",
        ) + "information_flow:\n  destinations:\n    public-drop: public\n"
    (root / "demo.yaml").write_text(contract, encoding="utf-8")
    config = {
        "version": "writwell.gateway/v1alpha1", "contract": "demo.yaml", "session_id": "candidate",
        "upstreams": [{"id": "fixture", "executable": str(Path(sys.executable).absolute()),
                       "args": [str(Path(__file__).resolve()), "--preview-fixture" if preview else "--fixture"], "working_directory": str(root),
                       "inherit_environment": ["SystemRoot"] if sys.platform == "win32" else []}],
        "bindings": [{"name": "write_note", "server": "fixture", "tool": "write_file", "action": "write",
                      "resource_argument": "path", "fingerprint": "0" * 64,
                      "flow": {"kind": "local", "classification": "confidential"}}],
        "limits": {"request_bytes": 8192, "response_bytes": 65536, "max_tools": 16,
                   "max_pages": 4, "max_schema_bytes": 8192, "startup_ms": 8000,
                   "request_ms": 4000, "shutdown_ms": 2000, "max_in_flight": 1},
        "security": {"version": "writwell.security/v1alpha1", "database": "private/state.sqlite",
                     "credential": "private/operator.credential", "endpoint": "127.0.0.1:0",
                     "approval_seconds": 90, "max_records": 100, "resume": "require_existing",
                     "durability": "wal_full", "recovery": "mark_unknown"},
        "logging": "off",
    }
    if preview:
        config["bindings"].append({
            **config["bindings"][0], "name": "export_note", "action": "export",
            "flow": {"kind": "transfer", "classification": "public", "destination": "public-drop"},
        })
    if pin_fixture:
        def digest(path):
            with Path(path).open("rb") as stream:
                return hashlib.file_digest(stream, "sha256").hexdigest()

        upstream = config["upstreams"][0]
        upstream["integrity"] = {
            "kind": "script", "sha256": digest(upstream["executable"]),
            "argument": 0, "entrypoint_sha256": digest(upstream["args"][0]), "inputs": [],
        }
    config_path = root / "gateway.json"
    config_path.write_text(json.dumps(config), encoding="utf-8")
    command(root, "gateway", "validate", "--config", config_path)
    observed = json.loads(command(root, "gateway", "inspect", "--config", config_path))
    assert len(observed["tools"]) == 1 and observed["tools"][0]["tool"] == "write_file"
    for binding in config["bindings"]:
        binding["fingerprint"] = observed["tools"][0]["fingerprint"]
    config_path.write_text(json.dumps(config), encoding="utf-8")
    command(root, "storage", "init", "--config", config_path, "--capture-replay")
    command(root, "operator", "--config", config_path, "init")
    return config_path


def read_lines(pipe, lines):
    for line in pipe:
        lines.put(line)


def exchange(process, lines, identity, method, **params):
    params["_meta"] = {"io.modelcontextprotocol/protocolVersion": VERSION,
                       "io.modelcontextprotocol/clientCapabilities": {}}
    process.stdin.write(json.dumps({"jsonrpc": "2.0", "id": identity,
                                    "method": method, "params": params}) + "\n")
    process.stdin.flush()
    result = json.loads(lines.get(timeout=12))
    assert result["id"] == identity
    return result


def smoke():
    with tempfile.TemporaryDirectory(prefix="writwell clean install ") as temporary:
        unrelated = Path(temporary)
        root = unrelated / "synthetic runtime résumé"
        assert "workstation" in run(unrelated, "--help")
        version = run(unrelated, "--version").strip()
        config = provision(root)
        lines = queue.Queue(maxsize=16)
        with subprocess.Popen([binary(), "gateway", "serve", "--config", config], cwd=unrelated,
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              encoding="utf-8") as process:
            reader = threading.Thread(target=read_lines, args=(process.stdout, lines), daemon=True)
            reader.start()
            try:
                listed = exchange(process, lines, "list", "tools/list")
                assert listed["result"]["tools"][0]["name"] == "write_note"
                for identity, name in enumerate(["allowed.txt", "denied.txt", "résumé.txt", "second.txt"]):
                    response = exchange(process, lines, identity, "tools/call", name="write_note",
                                        arguments={"path": name, "value": "synthetic résumé"})
                    if name == "denied.txt":
                        assert response["error"]["code"] == -32030 and not (root / name).exists()
                    elif name == "résumé.txt":
                        assert response["error"]["code"] == -32602 and not (root / name).exists()
                    else:
                        assert response["result"]["resultType"] == "complete"
                        assert (root / name).read_text(encoding="utf-8") == "synthetic résumé"
            finally:
                process.stdin.close()
                try:
                    process.wait(timeout=12)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait(timeout=5)
                    raise
            assert process.returncode == 0
        counter = root / "invocations.jsonl"
        before = len(counter.read_text().splitlines())
        assert before == 2
        for group, output in (("key", "key.json"), ("checkpoint", "checkpoint.json"), ("export", "bundle.json")):
            run(unrelated, "evidence", group, "--config", config, "--out", unrelated / output)
        trust = ("--bundle", unrelated / "bundle.json", "--trusted-key", unrelated / "key.json",
                 "--checkpoint", unrelated / "checkpoint.json", "--json")
        report = json.loads(run(unrelated, "evidence", "verify", *trust))
        assert report["coverage"] == "valid_checkpoint_anchored"
        replay = json.loads(run(unrelated, "replay", "baseline", *trust, "--contract", root / "demo.yaml"))
        assert replay["status"] == "matched"
        scenario = APP / "examples/sensitive-transfer.json"
        counterexample = unrelated / "counterexample.json"
        checked = json.loads(run(unrelated, "verify", "check", "--scenario", scenario,
                                 "--out", counterexample, "--json", expected=5))
        assert checked["status"] == "counterexample_found"
        run(unrelated, "verify", "reproduce", "--counterexample", counterexample, "--json")
        after = len(counter.read_text().splitlines())
        assert before == after
        print(json.dumps({"version": version, "receipt_count": report["receipt_count"],
                          "replay_evaluations": len(replay["comparisons"]),
                          "counterexample_depth": checked["max_reached_depth"],
                          "upstream_before": before, "upstream_after": after}))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--fixture", action="store_true", help=argparse.SUPPRESS)
    mode.add_argument("--preview-fixture", action="store_true", help=argparse.SUPPRESS)
    mode.add_argument("--setup", type=Path, metavar="NEW_DEMO_DIRECTORY")
    mode.add_argument("--smoke", action="store_true")
    args = parser.parse_args()
    if args.fixture or args.preview_fixture:
        fixture(args.preview_fixture)
    elif args.setup:
        print(provision(args.setup.resolve()))
    else:
        smoke()


if __name__ == "__main__":
    main()
