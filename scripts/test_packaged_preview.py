"""Exercise the extracted preview on a clean host layout, without source-tree binaries."""

import argparse
import json
import os
import queue
import re
import socket
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

import preview_state as state


PAYLOAD = "synthetic-preview-canary-72be1573"
CHECKS = {
    "configuration", "gateway_discovery", "workstation_auth", "allowed", "denied", "clearance",
    "approval", "substitution", "restart", "budget", "recovery", "evidence", "wrong_key",
    "changed_evidence", "checkpoint", "baseline", "counterfactual", "restrictive", "counterexample",
    "inconclusive", "offline_isolation",
}


def test_supervisor_exit(command, cwd, environment):
    """Kill the synthetic supervisor with a live loopback workstation."""
    with subprocess.Popen(command, cwd=cwd, env=environment, stdin=subprocess.PIPE,
                          stdout=subprocess.DEVNULL, stderr=subprocess.PIPE) as supervisor:
        events = queue.Queue(4)

        def read_ready():
            for _, line in zip(range(4), supervisor.stderr):
                match = re.fullmatch(rb"Local browser only: http://127\.0\.0\.1:([0-9]+)\r?\n", line)
                if match:
                    events.put_nowait(int(match[1]))
                    return
            events.put_nowait(None)

        watcher = threading.Thread(target=read_ready, daemon=True)
        watcher.start()
        try:
            port = events.get(timeout=35)
            assert port and 0 < port <= 65535
            with socket.create_connection(("127.0.0.1", port), timeout=2):
                pass
        finally:
            supervisor.kill()
            supervisor.wait(timeout=8)
            watcher.join(timeout=8)
            assert not watcher.is_alive()
    deadline = time.monotonic() + 8
    while True:
        remaining = deadline - time.monotonic()
        assert remaining > 0, "workstation port did not reach connection refused after supervisor exit"
        try:
            # Windows can wait for TCP retries before reporting a loopback refusal.
            with socket.create_connection(("127.0.0.1", port), timeout=min(3, remaining)):
                pass
        except ConnectionRefusedError:
            break
        except TimeoutError:
            pass
        time.sleep(0.05)


def accept(install, archive, commit, digest):
    with tempfile.TemporaryDirectory(prefix="writwell packaged acceptance ") as directory:
        root = Path(directory)
        scratch = root / "temporary state"
        scratch.mkdir()
        environment = {**os.environ, **dict.fromkeys(("TMP", "TEMP", "TMPDIR"), str(scratch))}
        command = [sys.executable, install / "examples/preview.py"]
        common = ["--synthetic", "--archive", archive, "--commit", commit, "--sha256", digest]
        private_values = (str(root), str(install), str(Path.home()), PAYLOAD)
        smoke = []

        def invoke(action, ordinal, expected=0, extra=(), closed=False):
            output = root / f"report-{ordinal}"
            result = subprocess.run([*command, action, *common, "--report-dir", output, *extra],
                                    stdin=subprocess.DEVNULL if closed else None, capture_output=True,
                                    cwd=root, env=environment, timeout=185, check=False)
            stdout = json.loads(result.stdout)
            assert result.returncode == expected, stdout
            assert json.loads((output / "report.json").read_bytes()) == stdout
            for content in (result.stdout, (output / "report.json").read_bytes(), (output / "report.md").read_bytes()):
                for private in private_values:
                    assert private not in content.decode("utf-8")
                    assert json.dumps(private)[1:-1] not in content.decode("utf-8")
            return stdout, result.stderr

        setup, diagnostics = invoke("setup", "setup")
        assert setup["cleanup"] == "retained"
        run_name = diagnostics.decode("utf-8", errors="replace").strip().replace("\\", "/").rsplit("/", 1)[-1]
        assert state.NAME.fullmatch(run_name)
        setup_root = scratch / run_name
        assert (setup_root / "runtime résumé/private/state.sqlite").is_file()
        refusal = subprocess.run([*command, "cleanup", run_name], cwd=root, env=environment,
                                 stdin=subprocess.DEVNULL, capture_output=True, timeout=12, check=False)
        assert refusal.returncode == 1 and setup_root.is_dir()
        assert not list(setup_root.rglob("invocations.jsonl"))

        for number in (1, 2):
            report, stderr = invoke("smoke", number, extra=("--keep",) if number == 1 else ())
            checks = {row["name"]: row["observed"] if "observed" in row else {} for row in report["checks"]
                      if row["status"] == "pass"}
            assert CHECKS <= checks.keys() and report["state"] == "pass", report
            assert checks["offline_isolation"] == {"before": 3, "after": 3}
            assert checks["counterexample"]["reproduced"] and checks["recovery"]["unknown"] == 1
            assert re.fullmatch(r"[0-9a-f]{64}", report["signer_fingerprint"])
            if number == 1:
                retained = stderr.decode("utf-8", errors="replace").strip().replace("\\", "/").rsplit("/", 1)[-1]
                assert state.NAME.fullmatch(retained)
                raw = (scratch / retained / "runtime résumé/allowed.txt").read_text(encoding="utf-8")
                assert raw == PAYLOAD
                resumed, _ = invoke("resume", "resume", extra=(retained,))
                assert resumed["state"] == "pass"
                observed = next(row["observed"] for row in resumed["checks"] if row["name"] == "evidence")
                assert observed["receipts"] == checks["evidence"]["receipts"]
            else:
                assert report["cleanup"] == "removed" and not stderr
            smoke.append(report)

        assert smoke[0]["signer_fingerprint"] != smoke[1]["signer_fingerprint"]
        assert smoke[0]["checks"] == smoke[1]["checks"]
        interrupted, stderr = invoke("tour", "interrupted", expected=1, closed=True)
        assert interrupted["state"] == "interrupted" and interrupted["cleanup"] == "removed", interrupted
        # The interactive stream carries a local pairing code. The shareable reports and stdout above exclude it.
        code = re.search(rb"One-use code: ([a-f0-9]{64})", stderr)
        assert code
        for output in (root / "report-interrupted").iterdir():
            assert code[1] not in output.read_bytes()
        assert {path.name for path in scratch.iterdir()} == {run_name, retained}
        test_supervisor_exit([*command, "tour", *common], root, environment)
        print(json.dumps({"smoke_iterations": len(smoke), "setup": "pass", "retained_resume": "pass",
                          "interrupted": interrupted["state"], "supervisor_exit": "port_released",
                          "redaction": "pass", "checks": smoke[1]["checks"]}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("install", type=lambda value: Path(value).resolve())
    parser.add_argument("archive", type=lambda value: Path(value).resolve())
    parser.add_argument("commit")
    parser.add_argument("digest")
    args = parser.parse_args()
    accept(args.install, args.archive, args.commit, args.digest)
