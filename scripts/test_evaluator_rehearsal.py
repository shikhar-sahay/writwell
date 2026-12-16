"""Execute the checked-in recipient shell blocks against the exact engineering candidate."""

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path


REPO = Path(__file__).resolve().parent.parent
GUIDES = REPO / "docs/release/preview"
PLATFORM = "windows" if os.name == "nt" else "ubuntu"
LANGUAGE = "powershell" if PLATFORM == "windows" else "sh"
RUN_NAME = re.compile(r"writwell-preview-[a-z0-9_]{8}")


def block(guide, name):
    pattern = rf"(?m)^\x60\x60\x60{LANGUAGE}\n# rehearsal: {name}\n([\s\S]*?)^\x60\x60\x60$"
    matched, = re.findall(pattern, (GUIDES / guide).read_text(encoding="utf-8"))
    return matched


def isolated_environment(root):
    work = root / "runtime-temp"
    home = root / "empty-home"
    work.mkdir()
    home.mkdir()
    env = {"HOME": str(home), "USERPROFILE": str(home), "PYTHONUTF8": "1"}
    for name in ("TMP", "TEMP", "TMPDIR"):
        env[name] = str(work)
    paths = [str(Path(sys.executable).parent)]
    if os.name == "nt":
        env["PATHEXT"] = ".COM;.EXE;.BAT;.CMD"
        for name in ("SystemRoot", "WINDIR", "COMSPEC"):
            if name in os.environ:
                env[name] = os.environ[name]
        paths.extend((str(Path(env["SystemRoot"]) / "System32"), env["SystemRoot"]))
    else:
        paths.extend(("/usr/bin", "/bin"))
    env["PATH"] = os.pathsep.join(paths)
    return env, work


def command(root, env, args, expected=0):
    observed = subprocess.run(args, cwd=root, env=env, stdin=subprocess.DEVNULL, capture_output=True,
                              timeout=180, check=False)
    if observed.returncode != expected:
        # The pairing code and local path can appear in stderr during the tour.
        raise AssertionError(f"recipient command returned {observed.returncode}, expected {expected}")
    return observed


def instructions(root, env, shell, guide, name):
    script = root / ("instructions.ps1" if os.name == "nt" else "instructions.sh")
    script.write_text(block(guide, name), encoding="utf-8")
    args = [shell, "-NoProfile", "-NonInteractive", "-File", script] if os.name == "nt" else [shell, script]
    return command(root, env, args)


def cleanup_through_terminal(root, env, cleanup, expected_path):
    if os.name == "nt":
        result = command(root, env, cleanup, expected=1)
        assert b"workspace_permissions" in result.stderr and expected_path.is_dir()
        return "noninteractive-refusal-verified"

    import pty
    import select
    import time

    master, terminal = pty.openpty()
    try:
        with subprocess.Popen(cleanup, cwd=root, env=env, stdin=terminal, stdout=subprocess.DEVNULL,
                              stderr=subprocess.PIPE, bufsize=0) as process:
            try:
                prompt = b""
                deadline = time.monotonic() + 10
                while not prompt.endswith(b" to confirm.\n"):
                    remaining = deadline - time.monotonic()
                    assert remaining > 0 and len(prompt) < 2048, "missing cleanup prompt"
                    ready, _, _ = select.select([process.stderr], [], [], remaining)
                    assert ready, "cleanup confirmation did not arrive"
                    line = process.stderr.readline()
                    assert line, "cleanup ended before confirmation"
                    prompt += line
                assert f"Synthetic cleanup target: {expected_path}\n".encode() in prompt
                os.write(master, f"DELETE {expected_path.name}\n".encode())
                assert process.wait(timeout=10) == 0 and not expected_path.exists()
            finally:
                if process.poll() is None:
                    process.kill()
    finally:
        os.close(master)
        os.close(terminal)
    return "interactive-removal-verified"


def rehearse(archive, record_path, candidate):
    shell = shutil.which("pwsh" if os.name == "nt" else "sh")
    assert shell, "documented shell unavailable"
    distribution = next(row for row in json.loads(record_path.read_bytes())["candidates"]
                        if row["id"] == candidate)
    assert archive.name == distribution["archive"]
    with tempfile.TemporaryDirectory(prefix="writwell-evaluator-rehearsal-") as temporary:
        root = Path(temporary)
        env, work = isolated_environment(root)
        env.update(WW_PREVIEW_ARCHIVE=archive.name, WW_PREVIEW_SHA256=distribution["archive_sha256"],
                   WW_PREVIEW_SOURCE=distribution["source_commit"], WW_PREVIEW_CANDIDATE=candidate)
        shutil.copyfile(archive, root / archive.name)
        trusted = root / "trusted"
        trusted.mkdir()
        for name in ("candidate_registry.py", "candidate_archive.py", "preview_package.py"):
            shutil.copyfile(REPO / "scripts" / name, trusted / name)
        shutil.copyfile(record_path, trusted / "registry.json")

        wrong_commit = command(root, env, [sys.executable, "trusted/candidate_registry.py", "--registry",
                                           "trusted/registry.json", "--json", "verify", candidate, archive.name,
                                           "--commit", "0" * 40], expected=1)
        assert json.loads(wrong_commit.stdout)["error"] == "expected source commit does not match registry"
        result = instructions(root, env, shell, "evaluator-start.md", "start")
        assert b'"integrity": "verified-against-expected-digest"' in result.stdout
        reports = {name: json.loads((root / f"{name}-report/report.json").read_bytes())
                   for name in ("doctor", "setup", "smoke")}
        assert all(item["state"] == "pass" for item in reports.values())
        assert all(item["package"]["archive_sha256"] == distribution["archive_sha256"] for item in reports.values())
        remaining, = work.iterdir()
        assert RUN_NAME.fullmatch(remaining.name) and reports["setup"]["cleanup"] == "retained"
        assert not list(remaining.rglob("invocations.jsonl"))
        assert reports["doctor"]["cleanup"] == reports["smoke"]["cleanup"] == "removed"
        smoke = {row["name"]: row.get("observed", {}) for row in reports["smoke"]["checks"] if row["status"] == "pass"}
        assert {"denied", "clearance", "approval", "substitution", "restart", "recovery", "budget", "wrong_key",
                "changed_evidence", "counterfactual", "restrictive", "inconclusive"} <= smoke.keys()
        assert smoke["offline_isolation"]["before"] == smoke["offline_isolation"]["after"]
        assert smoke["recovery"]["unknown"] == 1 and smoke["counterexample"]["reproduced"]

        instructions(root, env, shell, "evaluator-session.md", "diagnose")
        diagnosis = (root / "local-diagnosis/diagnostics.json").read_bytes()
        assert json.loads(diagnosis)["report"]["state"] == "pass"
        preview = [sys.executable, root / "installed/examples/preview.py"]
        stopped = command(root, env, [*preview, "tour", "--synthetic", "--archive", archive.name,
                                     "--commit", distribution["source_commit"], "--sha256",
                                     distribution["archive_sha256"], "--report-dir", "interrupted"], expected=1)
        interruption = json.loads(stopped.stdout)
        assert interruption["state"] == "interrupted" and interruption["cleanup"] == "removed"
        code = re.search(rb"One-use code: ([a-f0-9]{64})", stopped.stderr)
        assert code
        command(root, env, [*preview, "diagnose", "--report", "interrupted/report.json", "--output", "local-failure"])
        command(root, env, [*preview, "triage", "--diagnostic", "local-failure/diagnostics.json", "--output", "issue.md"])
        exports = [diagnosis, (root / "local-failure/diagnostics.json").read_bytes(),
                   (root / "local-failure/diagnostics.md").read_bytes(), (root / "issue.md").read_bytes()]
        assert b"Duplicate fingerprint" in exports[-1]
        for content in exports:
            assert code[1] not in content and b"synthetic-preview-canary-72be1573" not in content
            assert str(root).encode() not in content and json.dumps(str(root))[1:-1].encode() not in content

        cleaned = cleanup_through_terminal(root, env, [*preview, "cleanup", remaining.name], remaining)
        if os.name != "nt":
            assert not list(work.iterdir())
        print(json.dumps({"platform": PLATFORM, "source_commit": distribution["source_commit"],
                          "archive_sha256": distribution["archive_sha256"], "literal_start_guide": "passed",
                          "setup_dispatches": 0, "diagnostics_and_local_triage": "passed",
                          "closed_input": interruption["state"], "setup_cleanup": cleaned,
                          "smoke_cleanup": reports["smoke"]["cleanup"], "receipts": smoke["evidence"]["receipts"],
                          "replay_decisions": smoke["baseline"]["decisions"],
                          "counterexample_steps": smoke["counterexample"]["depth"], "upstream": smoke["offline_isolation"]}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--registry", required=True, type=Path)
    parser.add_argument("--candidate", required=True)
    args = parser.parse_args()
    rehearse(args.archive.resolve(strict=True), args.registry.resolve(strict=True), args.candidate)
