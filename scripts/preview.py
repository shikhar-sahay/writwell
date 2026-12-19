"""Doctor and guided evaluation for an extracted Writwell engineering package."""

import argparse
import platform
import shutil
import sys
import tarfile
import zipfile
from pathlib import Path

sys.dont_write_bytecode = True

import preview_package as package
import preview_report as reporting
import preview_diagnostics as diagnostics
import preview_triage as triage
import preview_run as run
import preview_state as state


demo = run.demo


ERRORS = (OSError, ValueError, TypeError, KeyError, RuntimeError, package.Blocked, KeyboardInterrupt,
          zipfile.BadZipFile, tarfile.TarError, run.subprocess.SubprocessError)
APP = Path(__file__).resolve().parent.parent


class Parser(argparse.ArgumentParser):
    def error(self, _message):
        self.exit(2, "Invalid preview arguments. Run with --help.\n")


def doctor(args, report):
    system, architecture, target = package.host()
    release = platform.freedesktop_os_release() if system == "linux" else {}
    if not target or (system == "linux" and (release.get("ID"), release.get("VERSION_ID")) != ("ubuntu", "24.04")):
        report.check("platform", "unsupported", "platform")
        return False
    report.check("platform")
    if architecture != "x86_64":
        report.check("architecture", "unsupported", "architecture")
        return False
    report.check("architecture")
    if sys.version_info < (3, 13):
        report.check("python", "unsupported", "python")
        return False
    report.check("python")
    checks = (
        ("integrity", lambda: manifest(args, report, target)),
        ("native_runtime", lambda: package.native_libraries(system)),
        ("temporary_state", package.temporary_state),
        ("loopback", package.loopback_port),
        ("binary", binary_check),
    )
    for name, check in checks:
        try:
            observed = check()
        except ERRORS as error:
            category = "native_runtime" if name == "native_runtime" and isinstance(error, OSError) else reporting.failure(error)
            report.check(name, "blocked", category)
            return False
        report.check(name, **({"files": observed} if name == "integrity" else {}))
    # Packaged offline analyses use the native CLI and standard library.
    report.check("analysis")
    browser = browser_available(system)
    report.check("browser", "pass" if browser else "warning", None if browser else "browser_optional")
    return True


def manifest(args, report, target):
    identity = package.verify(APP, args.archive, args.commit, args.sha256, target)
    report.package(identity)
    return identity["files"]


def binary_check():
    with package.tempfile.TemporaryDirectory(prefix="writwell-binary-check-") as directory:
        package.version_probe(demo.binary(), directory)


def browser_available(system):
    if system == "windows":
        import winreg
        location = r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\http\UserChoice"
        try:
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, location) as key:
                return bool(winreg.QueryValueEx(key, "ProgId")[0])
        except FileNotFoundError:
            return False
    return any(shutil.which(name) for name in ("firefox", "chromium", "google-chrome"))


def configure(evaluation):
    demo.provision(evaluation.root, preview=True, command=evaluation.command)
    evaluation.done()
    with run.gateway(evaluation.budget, evaluation.root):
        evaluation.report.check("gateway_discovery")


def report_directory(path):
    if path is None:
        return None
    path.mkdir(mode=0o700, parents=False, exist_ok=False)
    return path


def execute(args):
    system, architecture, _ = package.host()
    report = reporting.Report(system, architecture)
    output = root = instance = None
    retain = args.command in {"setup", "resume"}
    cleanup, outcome, stage = "not_created", "blocked", "integrity"
    try:
        output = report_directory(getattr(args, "report_dir", None))
        if output:
            report.write(output)
        if not doctor(args, report):
            return finish(report, output, outcome, cleanup)
        stage = "workspace"
        if args.command == "resume":
            root = state.locate(args.run)
        else:
            root, instance = state.create()
        retain = retain or getattr(args, "keep", False)
        with state.locked(root, instance):
            try:
                if args.command != "resume" and retain:
                    report.snapshot = root / diagnostics.SNAPSHOT
                    report.write_snapshot(report.snapshot)
                evaluation = run.Evaluation(root / "runtime r\u00e9sum\u00e9", report, interactive=args.command == "tour")
                if args.command in {"smoke", "tour"}:
                    evaluation.run()
                elif args.command == "resume":
                    state.bounded_tree(root)
                    # The retained bundle and trusted artifacts can be examined without opening SQLite.
                    result = evaluation.result("evidence", "verify", "--bundle", "evidence.json", "--trusted-key",
                                               "public.json", "--checkpoint", "checkpoint.json", "--json")
                    package.require(result["coverage"] == "valid_checkpoint_anchored", "unexpected_outcome")
                    report.check("evidence", receipts=result["receipt_count"])
                else:
                    configure(evaluation)
            finally:
                report.snapshot = None
        outcome = "pass"
    except ERRORS as error:
        category = reporting.failure(error)
        outcome = "interrupted" if category == "interrupt" else "failed"
        if "evaluation" in locals():
            stage = evaluation.stage
        report.check(stage, outcome, category)
    finally:
        if root is not None:
            if retain:
                cleanup = "retained"
                print(f"Local only, retained synthetic workspace: {root}", file=sys.stderr)
            else:
                try:
                    state.cleanup(root, instance)
                    cleanup = "removed"
                except ERRORS as error:
                    cleanup, outcome = "blocked", "failed"
                    report.check("cleanup", "blocked", reporting.failure(error))
    if cleanup == "retained" and instance is not None:
        report.finish(outcome, cleanup)
        try:
            with state.locked(root, instance):
                report.write_snapshot(root / diagnostics.SNAPSHOT)
        except ERRORS as error:
            outcome = "failed"
            report.check("workspace", "failed", reporting.failure(error))
    return finish(report, output, outcome, cleanup)


def finish(report, output, outcome, cleanup):
    report.finish(outcome, cleanup)
    if output:
        try:
            report.write(output)
        except ERRORS as error:
            outcome = "failed"
            report.check("workspace", "failed", reporting.failure(error))
            report.finish(outcome, cleanup)
    print(report.json(), end="")
    return 0 if outcome == "pass" else 1


def clean(args):
    try:
        root = state.locate(args.run)
        print(f"Synthetic cleanup target: {root}", file=sys.stderr)
        if not sys.stdin.isatty():
            raise package.Blocked("workspace_permissions")
        print(f"Type DELETE {root.name} to confirm.", file=sys.stderr)
        package.require(sys.stdin.readline(128).rstrip("\r\n") == f"DELETE {root.name}", "workspace_permissions")
        state.cleanup(root)
        print("Synthetic workspace removed.")
        return 0
    except ERRORS as error:
        print(f"Cleanup stopped ({reporting.failure(error)}).", file=sys.stderr)
        return 1


def main():
    parser = Parser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ("doctor", "setup", "smoke", "tour", "resume"):
        command = commands.add_parser(name)
        command.add_argument("--synthetic", action="store_true", required=True)
        command.add_argument("--archive", required=True, type=Path)
        command.add_argument("--commit", required=True)
        command.add_argument("--sha256", required=True)
        command.add_argument("--report-dir", type=Path)
        if name in {"smoke", "tour"}:
            command.add_argument("--keep", action="store_true", help="retain local-only diagnostics")
        if name == "resume":
            command.add_argument("run", help="retained run name for offline evidence inspection")
    cleanup = commands.add_parser("cleanup")
    cleanup.add_argument("run", help="retained synthetic run name, with interactive confirmation")
    diagnose = commands.add_parser("diagnose", help="collect redacted synthetic diagnostics locally")
    primary = diagnose.add_mutually_exclusive_group(required=True)
    primary.add_argument("--run", help="tracked retained synthetic run name")
    primary.add_argument("--report", type=Path, help="explicitly selected synthetic report")
    diagnose.add_argument("--previous-report", type=Path)
    diagnose.add_argument("--runtime-status", type=Path, help="explicit local owner status JSON to summarize")
    diagnose.add_argument("--output", type=Path, help="new local output directory")
    draft = commands.add_parser("triage", help="write a local issue draft from redacted diagnostics")
    draft.add_argument("--diagnostic", required=True, type=Path)
    draft.add_argument("--output", required=True, type=Path, help="new local Markdown file")
    draft.add_argument("--category", choices=sorted(triage.CATEGORIES))
    draft.add_argument("--impact", choices=sorted(triage.IMPACT), default="unknown")
    draft.add_argument("--severity", choices=sorted(triage.SEVERITY), default="unassessed")
    args = parser.parse_args()
    if args.command == "triage":
        try:
            triage.write(args)
            print("Local issue draft written.")
            return 0
        except ERRORS:
            print("Triage stopped. Check the diagnostic and use a new local output path.", file=sys.stderr)
            return 1
    if args.command == "diagnose":
        try:
            raw, lifecycle = diagnostics.load(args)
            earlier = diagnostics.read_json(args.previous_report, diagnostics.LIMIT) if args.previous_report else None
            status = diagnostics.read_json(args.runtime_status, diagnostics.LIMIT) if args.runtime_status else None
            print(diagnostics.write(diagnostics.collect(raw, lifecycle, earlier, status), args.output), end="")
            return 0
        except ERRORS:
            print("Diagnostic collection stopped. Check the selected report or retained synthetic run.", file=sys.stderr)
            return 1
    return clean(args) if args.command == "cleanup" else execute(args)


if __name__ == "__main__":
    sys.exit(main())
