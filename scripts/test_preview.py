"""Focused regressions for preview package trust, output and workspace lifecycle."""
import argparse
import hashlib
import json
import os
import subprocess
import sys
import tempfile
import unittest
import zipfile
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path
from unittest.mock import patch

import preview
import preview_package as package
import preview_report as reporting
import preview_state as state


CANARY = "canary-not-a-credential-9812"


class PackageChecks(unittest.TestCase):
    def test_manifest_requires_the_independent_archive_digest(self):
        with tempfile.TemporaryDirectory() as directory:
            archive = Path(directory, "test.zip")
            with zipfile.ZipFile(archive, "w") as writer:
                writer.writestr("MANIFEST.json", '{"working_tree":false}')
            digest = hashlib.sha256(archive.read_bytes()).hexdigest()
            self.assertEqual(package.archive_manifest(archive, digest), {"working_tree": False})
            with self.assertRaisesRegex(package.Blocked, "archive_digest"):
                package.archive_manifest(archive, "0" * 64)

    def test_manifest_rejects_duplicates_and_unsafe_paths(self):
        from io import BytesIO
        with self.assertRaisesRegex(package.Blocked, "manifest_duplicate"):
            package.bounded_json(BytesIO(b'{"entry":1,"entry":2}'))
        for entry in ("../other", "c:/other", "/elsewhere", "notices/aux.txt", "notices/./file"):
            with self.subTest(entry=entry), self.assertRaisesRegex(package.Blocked, "unsafe_manifest_path"):
                package.manifest_path(Path.cwd(), entry)

    def test_extracted_directory_rejects_unmanifested_entries(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "MANIFEST.json").touch()
            (root / "examples").mkdir()
            (root / "examples/preview.py").touch()
            package.require_manifest_tree(root, {"examples/preview.py"})
            (root / "examples/local.py").touch()
            with self.assertRaisesRegex(package.Blocked, "unexpected_package_file"):
                package.require_manifest_tree(root, {"examples/preview.py"})

    def test_an_unsupported_host_stops_before_archive_io(self):
        args = argparse.Namespace(archive=Path(CANARY), commit=CANARY, sha256=CANARY)
        result = reporting.Report("other", "other")
        with patch.object(preview.package, "host", return_value=("other", "other", None)):
            self.assertFalse(preview.doctor(args, result))
        self.assertEqual(result.data["checks"][0]["status"], "unsupported")
        self.assertNotIn(CANARY, result.json())


class WorkspaceChecks(unittest.TestCase):
    def test_new_workspaces_are_distinct_and_delete_only_owned_files(self):
        with tempfile.TemporaryDirectory() as directory, patch.object(state, "parent", return_value=Path(directory)):
            first, instance = state.create()
            second, other = state.create()
            self.assertNotEqual(first, second)
            keep = Path(directory, "do-not-touch")
            keep.write_text(CANARY)
            (first / "synthetic notes").mkdir()
            (first / "synthetic notes" / "résumé.txt").write_text("fixture")
            state.cleanup(first, instance)
            self.assertFalse(first.exists())
            self.assertTrue(second.is_dir())
            self.assertEqual(keep.read_text(), CANARY)
            state.cleanup(second, other)

    def test_relatives_unrelated_roots_and_hardlinks_fail_closed(self):
        with tempfile.TemporaryDirectory() as directory, patch.object(state, "parent", return_value=Path(directory)):
            root, instance = state.create()
            outside = Path(directory, "sentinel")
            outside.write_text(CANARY)
            for unrelated in (Path(directory), Path(directory, ".."), Path(directory, "missing")):
                with self.assertRaises(package.Blocked):
                    state.cleanup(unrelated)
            link = root / "linked"
            os.link(outside, link)
            with self.assertRaisesRegex(package.Blocked, "unsafe_workspace_entry"):
                state.cleanup(root, instance)
            self.assertEqual(outside.read_text(), CANARY)
            link.unlink()
            state.cleanup(root, instance)

    def test_lock_prevents_cleanup_and_is_released(self):
        with tempfile.TemporaryDirectory() as directory, patch.object(state, "parent", return_value=Path(directory)):
            root, instance = state.create()
            with state.locked(root, instance):
                with self.assertRaisesRegex(package.Blocked, "workspace_busy"):
                    state.cleanup(root, instance)
            state.cleanup(root, instance)

    def test_runtime_owner_lock_prevents_removal(self):
        with tempfile.TemporaryDirectory() as directory, patch.object(state, "parent", return_value=Path(directory)):
            root, instance = state.create()
            owner = root / ".writwell-owner"
            owner.write_bytes(b"")
            payload = root / "fixture.txt"
            payload.write_text("fixture")
            with state.lock_file(owner):
                with self.assertRaisesRegex(package.Blocked, "workspace_busy"):
                    state.cleanup(root, instance)
                self.assertTrue(payload.is_file())
            state.cleanup(root, instance)

    def test_cancelled_evaluation_writes_safe_reports_and_removes_owned_state(self):
        with tempfile.TemporaryDirectory() as directory:
            parent = Path(directory)
            args = argparse.Namespace(command="smoke", report_dir=parent / "reports", keep=False)
            with patch.object(state, "parent", return_value=parent), patch.object(preview, "doctor", return_value=True):
                with patch.object(preview.run.Evaluation, "run", side_effect=KeyboardInterrupt(CANARY)):
                    with redirect_stdout(StringIO()) as stdout, redirect_stderr(StringIO()) as stderr:
                        self.assertEqual(preview.execute(args), 1)
            report = (args.report_dir / "report.json").read_text(encoding="utf-8")
            self.assertEqual(json.loads(report)["state"], "interrupted")
            self.assertEqual(json.loads(report)["cleanup"], "removed")
            self.assertEqual([path.name for path in parent.iterdir()], ["reports"])
            for output in (report, (args.report_dir / "report.md").read_text(), stdout.getvalue(), stderr.getvalue()):
                self.assertNotIn(CANARY, output)


class RedactionChecks(unittest.TestCase):
    def test_report_only_accepts_typed_public_values(self):
        report = reporting.Report(CANARY, CANARY)
        report.check("evidence", "failed", CANARY, coverage=CANARY, receipts=CANARY, unfiltered=str({"key": CANARY}))
        report.finish("failed", "not_created")
        self.assertNotIn(CANARY, report.json())
        self.assertNotIn(CANARY, report.markdown())
        self.assertEqual(report.data["checks"][0]["category"], "invalid_output")

    def test_argument_errors_do_not_echo_input(self):
        script = Path(preview.__file__)
        with tempfile.TemporaryDirectory() as directory:
            failed = subprocess.run([sys.executable, script, CANARY], cwd=directory,
                                    capture_output=True, text=True, timeout=10)
        self.assertEqual(failed.returncode, 2)
        self.assertNotIn(CANARY, failed.stdout + failed.stderr)


if __name__ == "__main__":
    unittest.main()
