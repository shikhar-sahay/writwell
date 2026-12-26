"""Lifecycle and redaction tests for the trusted source launcher."""

import contextlib
import io
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import dev
import preview_run as run
import preview_state as state


class SourceLauncher(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="writwell owner tests ")
        self.addCleanup(self.temporary.cleanup)
        self.parent = Path(self.temporary.name).resolve()
        self.addCleanup(patch.stopall)
        patch.object(state, "parent", return_value=self.parent).start()

    def fixture_run(self, callback):
        output = io.StringIO()
        with patch.object(dev, "diagnostics"), patch.object(dev, "built"), patch.object(dev, "start", callback), \
                contextlib.redirect_stdout(output), contextlib.redirect_stderr(io.StringIO()):
            result = dev.operate("start", False, None)
        return result, json.loads(output.getvalue())

    def test_missing_tool_has_a_specific_action(self):
        with patch.object(dev.shutil, "which", return_value=None):
            with self.assertRaisesRegex(dev.OperatorError, "pnpm is missing from PATH"):
                dev.executable("pnpm")

    def test_repeat_creates_independent_workspaces(self):
        roots = []

        def launch(evaluation, observe, stop):
            roots.append(evaluation.root.parent)
            self.assertTrue((roots[-1] / dev.MARKER).is_file())

        for _ in range(2):
            code, report = self.fixture_run(launch)
            self.assertEqual(code, 0)
            self.assertEqual(report["cleanup"], "removed")
        self.assertNotEqual(*roots)
        self.assertFalse(any(root.exists() for root in roots))

    def test_failure_preserves_stage_without_releasing_sensitive_details(self):
        def fail(evaluation, observe, stop):
            evaluation.stage = "gateway_discovery"
            evaluation.root.mkdir()
            (evaluation.root / "synthetic-canary").write_text("owner-secret-value", encoding="utf-8")
            raise RuntimeError("owner-secret-value")

        code, report = self.fixture_run(fail)
        self.assertEqual(code, 1)
        self.assertEqual(report["checks"][0]["name"], "gateway_discovery")
        self.assertNotIn("owner-secret-value", json.dumps(report))
        self.assertEqual(report["cleanup"], "removed")
        self.assertEqual(list(self.parent.iterdir()), [])

    def test_interrupted_launch_removes_only_its_own_tree(self):
        sentinel = self.parent / "unrelated.txt"
        sentinel.write_text("keep", encoding="utf-8")

        def interrupt(evaluation, observe, stop):
            raise KeyboardInterrupt()

        code, report = self.fixture_run(interrupt)
        self.assertEqual(code, 130)
        self.assertEqual((report["state"], report["cleanup"]), ("interrupted", "removed"))
        self.assertEqual(list(self.parent.iterdir()), [sentinel])

    def test_clean_rejects_other_preview_runs_and_parent_paths(self):
        other, instance = state.create()
        with self.assertRaises(OSError):
            dev.clean(other.name)
        with self.assertRaises(dev.package.Blocked):
            dev.clean("../outside")
        self.assertTrue(other.is_dir())
        state.cleanup(other, instance)

    def test_clean_requires_confirmation_and_refuses_active_workspace(self):
        root, _ = state.create()
        (root / dev.MARKER).touch()
        with state.locked(root), self.assertRaises(dev.package.Blocked):
            dev.clean(root.name)
        with patch.object(sys, "stdin", io.StringIO("DELETE wrong-run\n")), self.assertRaises(dev.package.Blocked):
            dev.clean(root.name)
        self.assertTrue(root.is_dir())
        with patch.object(sys, "stdin", io.StringIO(f"DELETE {root.name}\n")):
            dev.clean(root.name)
        self.assertFalse(root.exists())

    def test_process_cleanup_does_not_target_unrelated_processes(self):
        # Both children are created by this test. Only the owned supervision context may stop its child.
        args = ("-c", "import sys; sys.stdin.read()")
        with subprocess.Popen([sys.executable, *args], stdin=subprocess.PIPE) as unrelated:
            try:
                with self.assertRaises(KeyboardInterrupt):
                    with run.process(args, self.parent, binary=sys.executable) as owned:
                        raise KeyboardInterrupt()
                self.assertEqual(owned.returncode, 0)
                self.assertIsNone(unrelated.poll())
            finally:
                unrelated.stdin.close()
                unrelated.wait(timeout=5)


if __name__ == "__main__":
    unittest.main()
