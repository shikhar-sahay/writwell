"""Diagnostics accept structured synthetic observations and omit all raw details."""

import io
import json
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest.mock import patch

import preview
import preview_diagnostics as diagnostics
import preview_report as reporting
import preview_state as state


CANARY = "Synthetic-auth-cookie /Users/evaluator/â˜ƒ OPAQUE-DIAGNOSTIC-CANARY"


def synthetic_report():
    return reporting.Report("windows", "x86_64")


class DiagnosticsTests(unittest.TestCase):
    def test_malformed_nested_unicode_paths_and_auth_messages_are_excluded(self):
        report = synthetic_report()
        report.check("workstation_auth", "failed", "auth_logout", receipts=21)
        report.data["limitations"] = [CANARY]
        report.data["signer_fingerprint"] = "c" * 64
        report.data["checks"][0].update(action=CANARY, raw_error={"message": CANARY})
        report.data["checks"][0]["observed"].update(
            unknown=CANARY, result={"nested": CANARY}, reproduced={"secret": CANARY}, path=CANARY)
        report.data["checks"].append({"name": ["malformed", CANARY], "status": {"auth": CANARY}})
        report.data["platform"] = {"system": CANARY}
        report.data["package"] = {"identity": CANARY * 150, "commit": "a" * 40, "archive_sha256": "b" * 64}
        result = diagnostics.collect(report.data)
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "new-output"
            diagnostics.write(result, output)
            for receiver in output.iterdir():
                contents = receiver.read_text(encoding="utf-8")
                self.assertNotIn(CANARY, contents)
                self.assertNotIn("OPAQUE-DIAGNOSTIC-CANARY", contents)
                self.assertNotIn("c" * 64, contents)
        self.assertEqual(result["report"]["architecture"], "x86_64")
        self.assertEqual(result["report"]["checks"][0]["observed"], {"receipts": 21})
        self.assertEqual(result["failures"][0]["class"], "authentication-failure")

    def test_operator_status_projection_omits_raw_status_and_event_metadata(self):
        raw = {
            "endpoint": CANARY,
            "session": {"credential": CANARY},
            "deployment": {"ingress": "http_only", "limits": {"path": CANARY}},
            "operations": {
                "format": diagnostics.RUNTIME_FORMAT,
                "readiness": CANARY,
                "uptime_seconds": True,
                "observations": {
                    "counters": {"dispatch_attempted": 2, "ambiguous_outcome": {"metadata": CANARY}, CANARY: 9},
                    "recent": [{"category": "request_timeout", "uptime_seconds": 1, "error": CANARY},
                               {"category": CANARY, "uptime_seconds": 2}],
                },
            },
        }
        result = diagnostics.collect(synthetic_report().data, runtime=raw)
        self.assertEqual(result["runtime"]["counters"], {"dispatch_attempted": 2})
        self.assertEqual(result["runtime"]["ingress"], "http_only")
        self.assertEqual(result["runtime"]["recent"], [{"category": "request_timeout", "uptime_seconds": 1}])
        self.assertEqual(result["runtime"]["readiness"], "unclassified")
        self.assertIsNone(result["runtime"]["uptime_seconds"])
        self.assertNotIn("OPAQUE-DIAGNOSTIC-CANARY", json.dumps(result))
        self.assertNotIn("OPAQUE-DIAGNOSTIC-CANARY", diagnostics.render(result))
        raw["operations"]["observations"]["recent"] *= 17
        with self.assertRaises(ValueError):
            diagnostics.collect(synthetic_report().data, runtime=raw)

    def test_deadline_remains_unknown_and_other_failures_keep_phase(self):
        report = synthetic_report()
        report.check("workstation_auth", "failed", "deadline")
        report.check("gateway_discovery", "failed", "mcp_protocol")
        report.check("cleanup", "blocked", "workspace_busy")
        observed = diagnostics.collect(report.data)["failures"]
        self.assertEqual([entry["class"] for entry in observed],
                         ["unknown-failure", "mcp-protocol-mismatch", "cleanup-failure"])

    def test_reproducibility_requires_matching_observations(self):
        report = synthetic_report()
        report.check("evidence", "failed", "unexpected_outcome")
        past = synthetic_report()
        past.check("evidence", "failed", "unexpected_outcome", receipts=20)
        self.assertEqual(diagnostics.collect(report.data, previous=past.data)["reproducibility"],
                         "matching-failure-in-selected-report")
        self.assertEqual(diagnostics.collect(report.data, previous=report.data)["reproducibility"],
                         "same-observations-independence-unestablished")
        self.assertEqual(diagnostics.collect(report.data, previous=synthetic_report().data)["reproducibility"],
                         "selected-report-did-not-match")

    def test_cli_fails_safely_on_malformed_oversized_files(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / CANARY.split()[0]
            for value in (b"invalid JSON containing a secret", b" " * (diagnostics.LIMIT + 1)):
                path.write_bytes(value)
                with patch("sys.argv", ["preview.py", "diagnose", "--report", str(path)]):
                    with redirect_stdout(io.StringIO()) as out, redirect_stderr(io.StringIO()) as err:
                        self.assertEqual(preview.main(), 1)
                self.assertEqual(out.getvalue(), "")
                self.assertNotIn(str(path), err.getvalue())
                self.assertNotIn("secret", err.getvalue())

    def test_interrupted_cleanup_preserves_tracking_for_retry(self):
        with tempfile.TemporaryDirectory() as directory, patch.object(state, "parent", return_value=Path(directory)):
            root, identity = state.create()
            first, second = root / "first", root / "second"
            first.touch()
            second.touch()
            unlink = Path.unlink
            removed = []

            def interrupt(path, *args, **kwargs):
                if path in {first, second}:
                    if removed:
                        raise KeyboardInterrupt
                    removed.append(path)
                return unlink(path, *args, **kwargs)

            with patch.object(Path, "unlink", interrupt), self.assertRaises(KeyboardInterrupt):
                state.cleanup(root, identity)
            self.assertEqual(len(removed), 1)
            self.assertTrue((root / state.MARKER).is_file())
            self.assertTrue((root / state.LOCK).is_file())
            state.cleanup(root, identity)
            self.assertFalse(root.exists())

    def test_workstation_transport_timeout_keeps_unknown_cause(self):
        with patch.object(preview.run.http.client, "HTTPConnection", side_effect=TimeoutError):
            with self.assertRaises(TimeoutError) as failure:
                preview.run.workstation_login(preview.run.Budget(1), ("http://127.0.0.1:1", 1, "synthetic"))
        report = synthetic_report()
        report.check("workstation_auth", "failed", reporting.failure(failure.exception))
        observed, = diagnostics.collect(report.data)["failures"]
        self.assertEqual(observed, {"step": "workstation_auth", "error": "deadline", "class": "unknown-failure"})

    def test_committed_checkpoint_survives_partial_write(self):
        with tempfile.TemporaryDirectory() as directory, patch.object(state, "parent", return_value=Path(directory)):
            root, identity = state.create()
            report = synthetic_report()
            with state.locked(root, identity):
                report.snapshot = root / diagnostics.SNAPSHOT
                report.check("gateway_discovery")
                (root / ".checkpoint-incomplete").write_text(CANARY, encoding="utf-8")
            args = type("Args", (), {"run": root.name, "report": None})()
            raw, lifecycle = diagnostics.load(args)
            self.assertEqual(lifecycle, "idle")
            self.assertEqual(raw["state"], "running")
            self.assertEqual(raw["checks"][0]["name"], "gateway_discovery")
            self.assertNotIn(CANARY, json.dumps(raw))
            with state.locked(root, identity), self.assertRaisesRegex(ValueError, "busy"):
                diagnostics.load(args)
            state.cleanup(root, identity)
