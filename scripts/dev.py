"""Launch Writwell from a trusted source checkout with disposable synthetic data."""

import argparse
from contextlib import closing
import http.client
import json
import os
import re
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path

sys.dont_write_bytecode = True

import preview_package as package
import preview_report as reporting
import preview_run as run
import preview_state as state

ROOT = Path(__file__).resolve().parent.parent
BINARY = ROOT / "target/debug" / ("writwell.exe" if sys.platform == "win32" else "writwell")
ASSETS = ROOT / "frontend/dist"
SCENARIO = ROOT / "verification/examples/sensitive-transfer.json"
MARKER = ".writwell-dev"
ERRORS = (OSError, ValueError, KeyError, RuntimeError, package.Blocked,
          subprocess.SubprocessError, http.client.HTTPException, KeyboardInterrupt)


class OperatorError(Exception):
    """A diagnostic that is safe to display and intentionally excludes child output."""


def executable(name):
    program = shutil.which(name + ".cmd" if name == "pnpm" and sys.platform == "win32" else name)
    if program is None:
        raise OperatorError(f"{name} is missing from PATH. See CONTRIBUTING.md for the supported toolchain.")
    return program


def tool_version(name, pattern):
    program = executable(name)
    try:
        result = subprocess.run([program, "--version"], cwd=ROOT, capture_output=True,
                                text=True, timeout=45, check=False)
    except (OSError, subprocess.SubprocessError) as error:
        raise OperatorError(f"{name} did not start or timed out. Check its local installation.") from error
    match = re.fullmatch(pattern, result.stdout.strip())
    if result.returncode or not match:
        raise OperatorError(f"{name} is outside the supported version range or failed to start. See CONTRIBUTING.md.")
    return program, match[1]


def diagnostics():
    system, architecture, _ = package.host()
    if system == "linux":
        import platform
        release = platform.freedesktop_os_release()
        if (release.get("ID"), release.get("VERSION_ID")) != ("ubuntu", "24.04"):
            raise OperatorError("Use Ubuntu 24.04 for supported Linux source-launcher acceptance.")
    if system not in {"windows", "linux"} or architecture != "x86_64":
        raise OperatorError("Source launcher acceptance covers Windows and Ubuntu 24.04 on x86-64.")
    if sys.version_info < (3, 13):
        raise OperatorError("Use Python 3.13 or later.")
    package.temporary_state()
    package.loopback_port()


def build_tools():
    cargo, rust = tool_version("cargo", r"cargo (1\.100\.1)(?: .*)?")
    _, node = tool_version("node", r"(v22\.(?:17|18|19|[2-9][0-9]|[1-9][0-9]{2,})\.\d+)")
    pnpm, pnpm_version = tool_version("pnpm", r"(10\.12\.4)")
    print(f"Build tools ready. Cargo {rust}, Node {node}, pnpm {pnpm_version}.", file=sys.stderr)
    return cargo, pnpm


def build():
    cargo, pnpm = build_tools()
    for description, command in (
        ("locked Rust build", [cargo, "build", "--locked", "-p", "writwell-cli"]),
        ("frozen frontend installation", [pnpm, "--dir", "frontend", "install", "--frozen-lockfile"]),
        ("production frontend build", [pnpm, "--dir", "frontend", "build"]),
    ):
        print(f"Running {description}.", file=sys.stderr, flush=True)
        try:
            result = subprocess.run(command, cwd=ROOT, timeout=900, check=False)
        except (OSError, subprocess.SubprocessError) as error:
            raise OperatorError(f"The {description} could not finish. Review the configured tools and rerun with --build.") from error
        if result.returncode:
            raise OperatorError(f"The {description} failed. Review the build output before restarting.")


def built():
    if not BINARY.is_file() or not (ASSETS / "index.html").is_file():
        raise OperatorError("Build output is missing. Run start --build or demo --build from this checkout.")
    try:
        with package.tempfile.TemporaryDirectory(prefix="writwell-source-probe-") as directory:
            package.version_probe(BINARY, directory)
    except ERRORS as error:
        raise OperatorError("The source CLI probe failed. Rebuild and check the native runtime prerequisites.") from error


def ready(endpoint):
    with closing(http.client.HTTPConnection("127.0.0.1", endpoint[1], timeout=3)) as connection:
        connection.request("GET", "/")
        response = connection.getresponse()
        package.require(response.status == 200, "configuration")


def hold(client):
    print("Press Enter or Ctrl+C to stop this launch and remove its synthetic state.",
          file=sys.stderr, flush=True)
    stopped = threading.Event()

    def wait_for_input():
        try:
            sys.stdin.readline()
        finally:
            stopped.set()

    threading.Thread(target=wait_for_input, daemon=True).start()
    while not stopped.wait(0.25):
        package.require(client.child.poll() is None, "process_exit")


def start(evaluation, observe, stop=hold):
    root = evaluation.root
    run.demo.provision(root, preview=True, command=evaluation.command, pin_fixture=True)
    evaluation.done()
    evaluation.stage = "gateway_discovery"
    with run.gateway(evaluation.budget, root, binary=BINARY) as gateway:
        package.require(run.invocation_count(root) == 0, "unexpected_outcome")
        evaluation.done(upstream=0, gateway_ms=elapsed(evaluation.started))
        evaluation.stage = "workstation_ready"
        with run.workstation(evaluation.budget, root, binary=BINARY, assets=ASSETS) as endpoint:
            ready(endpoint)
            evaluation.done(workstation_ms=elapsed(evaluation.started))
            observe(endpoint)
            stop(gateway)


def show_pairing(endpoint):
    # Entry points that call this function require an interactive terminal.
    print(f"Local browser only: {endpoint[0]}\nWorkstation code: {endpoint[2]}",
          file=sys.stderr, flush=True)


def elapsed(started):
    return round((time.monotonic() - started) * 1000)


def operate(mode, rebuild, report_dir, *, observe=show_pairing, stop=hold):
    diagnostics()
    if report_dir is not None:
        report_dir.mkdir(mode=0o700, exist_ok=False)
    overall = time.monotonic()
    if rebuild:
        build()
    built()
    build_ms = elapsed(overall)
    print("Using the source CLI and production frontend from this checkout.", file=sys.stderr)
    system, architecture, _ = package.host()
    report = reporting.Report(system, architecture)
    report.data["limitations"] = [
        "Trusted local source checkout. Build outputs are selected from this checkout.",
        "Local synthetic fixtures and no model service. Source execution is separate from verified archives.",
    ]
    report.data["source_mode"] = mode
    report.data["build"] = "requested" if rebuild else "reused"
    report.data["build_ms"] = build_ms
    root = instance = evaluation = None
    outcome, cleanup = "failed", "not_created"
    try:
        root, instance = state.create()
        with state.locked(root, instance):
            (root / MARKER).touch(exist_ok=False)
            runtime = root / "runtime r\u00e9sum\u00e9"
            evaluation = run.Evaluation(runtime, report, interactive=mode == "demo",
                                        binary=BINARY, assets=ASSETS, scenario=SCENARIO)
            evaluation.started = time.monotonic()
            if mode == "start":
                print(f"Local synthetic run: {root.name}", file=sys.stderr, flush=True)
                start(evaluation, observe, stop)
            else:
                evaluation.run()
        outcome = "pass"
    except ERRORS as error:
        category = reporting.failure(error)
        if isinstance(error, KeyboardInterrupt):
            outcome = "interrupted"
        stage = evaluation.stage if evaluation is not None else "workspace"
        report.check(stage, outcome, category)
        print(f"{stage} stopped ({category}).", file=sys.stderr)
        if stage in reporting.HINTS:
            print(reporting.HINTS[stage], file=sys.stderr)
    finally:
        if root is not None:
            try:
                state.cleanup(root, instance)
                cleanup = "removed"
            except ERRORS as error:
                cleanup, outcome = "blocked", "failed"
                report.check("cleanup", "failed", reporting.failure(error))
                print(f"Cleanup stopped. After the processes have closed, inspect {root.name} with dev clean.",
                      file=sys.stderr)
    report.data["elapsed_ms"] = elapsed(overall)
    report.finish(outcome, cleanup)
    if report_dir is not None:
        report.write(report_dir)
    print(report.json(), end="")
    return 0 if outcome == "pass" else 130 if outcome == "interrupted" else 1


def clean(name):
    root = state.locate(name)
    with state.locked(root) as instance:
        package.require(package.regular(root / MARKER).st_size == 0, "workspace_marker")
    print(f"Synthetic cleanup target: {root}", file=sys.stderr)
    print(f"Type DELETE {name} to confirm.", file=sys.stderr)
    package.require(sys.stdin.readline(128).rstrip("\r\n") == f"DELETE {name}", "workspace_permissions")
    state.cleanup(root, instance)
    print("Synthetic workspace removed.")


def scope():
    """Run the maintained three-context scenario and return only its effect witness."""
    node = executable("node")
    if not (ROOT / "integration/mcp/node_modules/@modelcontextprotocol/client").is_dir():
        raise OperatorError("Install the pinned scope fixture with pnpm --dir integration/mcp install --frozen-lockfile.")
    built()
    environment = {name: value for name, value in os.environ.items()
                   if name.upper() in {"SYSTEMROOT", "WINDIR", "TEMP", "TMP", "TMPDIR"}}
    environment["WRITWELL_BINARY"] = str(BINARY)
    result = subprocess.run([node, "--test", "--test-reporter=tap", "--test-name-pattern",
                             "one gateway isolates three contexts, scoped grants and shared budget",
                             "integration/mcp/contexts.test.mjs"], cwd=ROOT, capture_output=True,
                            encoding="utf-8", errors="replace", timeout=240, check=False, env=environment)
    if result.returncode:
        raise OperatorError("Scoped fixture failed. Run the documented single MCP test for local details.")
    for line in result.stdout.splitlines():
        if line.startswith('# {"scope_witness":'):
            evidence = json.loads(line[2:])["scope_witness"]
            require_scope_witness(evidence)
            print(json.dumps(evidence, indent=2))
            return 0
    raise OperatorError("The scoped fixture completed without its independent witness.")


def require_scope_witness(value):
    package.require(
        set(value) == {"workflow", "revoked_call", "upstream_before", "upstream_after",
                       "unaffected_operation", "committed_budget", "offline_before", "offline_after"}
        and value["workflow"] == "revoked"
        and value["revoked_call"] == -32032
        and value["upstream_before"] == value["upstream_after"] == 3
        and value["unaffected_operation"] is True
        and value["committed_budget"] == value["offline_before"] == value["offline_after"] == 4,
        "unexpected_outcome",
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="mode")
    commands.add_parser("doctor", help="check prerequisites and report whether outputs can be reused")
    for name, help_text in (
        ("start", "open an empty local workstation for this synthetic launch"),
        ("demo", "walk through real synthetic requests and approve an exact request in the browser"),
        ("smoke", "run the same synthetic demonstration with the local operator CLI"),
    ):
        command = commands.add_parser(name, help=help_text)
        command.add_argument("--build", action="store_true", help="build locked Rust and production frontend outputs")
        command.add_argument("--report-dir", type=Path, help="write redacted report into a new directory")
    commands.add_parser("scope", help="prove scoped workflow revocation with an independent synthetic effect witness")
    cleanup = commands.add_parser("clean", help="confirm cleanup of an inactive launcher-owned workspace")
    cleanup.add_argument("run_name")
    args = parser.parse_args(sys.argv[1:] or ["start"])
    try:
        if args.mode in {"start", "demo", "clean"} and not (sys.stdin.isatty() and sys.stderr.isatty()):
            raise OperatorError("Use an interactive terminal for pairing or confirmed cleanup. Use smoke for automation.")
        if args.mode == "doctor":
            diagnostics()
            build_tools()
            built()
            print("Local prerequisites and reusable outputs are ready.")
            return 0
        if args.mode == "scope":
            return scope()
        if args.mode == "clean":
            clean(args.run_name)
            return 0
        return operate(args.mode, args.build, args.report_dir)
    except OperatorError as error:
        print(error, file=sys.stderr)
        return 1
    except ERRORS as error:
        print(f"Local development operation stopped ({reporting.failure(error)}).", file=sys.stderr)
        return 130 if isinstance(error, KeyboardInterrupt) else 1


if __name__ == "__main__":
    raise SystemExit(main())
