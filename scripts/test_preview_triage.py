"""Exercise the local issue draft and its privacy-preserving grouping."""

import re
import tempfile
import unittest
from pathlib import Path

import preview_diagnostics as diagnostics
import preview_report as reporting
import preview_triage as triage


class TriageTests(unittest.TestCase):
    def report(self, error="auth_logout"):
        report = reporting.Report("windows", "x86_64")
        report.check("workstation_auth", "failed", error, states=1)
        report.finish("failed", "retained")
        return diagnostics.collect(report.data)

    def test_draft_uses_allowlisted_fields_and_unassessed_default(self):
        diagnostic = self.report()
        diagnostic["raw"] = "RAW-PATH-SECRET-CANARY"
        diagnostic["failures"][0]["step"] = "RAW-PATH-SECRET-CANARY"
        diagnostic["report"]["checks"][0]["action"] = "RAW-PATH-SECRET-CANARY"
        text = triage.draft(diagnostic)
        self.assertIn("Expected", text)
        self.assertIn("auth_logout", text)
        self.assertIn("needs-investigation", text)
        self.assertIn("unassessed", text)
        self.assertIn("Evaluator impact **unknown**", text)
        self.assertNotIn("RAW-PATH-SECRET-CANARY", text)
        self.assertRegex(text, r"Duplicate fingerprint `[0-9a-f]{24}`")

    def test_fingerprint_groups_symptoms_across_candidates(self):
        first, second = self.report(), self.report()
        for instance, character in ((first, "a"), (second, "b")):
            instance["report"]["package"] = {"commit": character * 40, "archive_sha256": "c" * 64,
                                              "identity": f"writwell-0.1.0-{character*12}-windows-x86_64"}
        def fingerprint(data):
            return re.search(r"Duplicate fingerprint `([0-9a-f]+)`", triage.draft(data)).group(1)
        self.assertEqual(fingerprint(first), fingerprint(second))
        self.assertNotEqual(fingerprint(first), fingerprint(self.report("auth_revocation")))

    def test_issue_is_exclusive_local_output(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "source"
            diagnostics.write(self.report(), source)
            output = root / "draft.md"
            options = type("Args", (), {"diagnostic": source / "diagnostics.json", "output": output,
                                        "category": "interoperability", "impact": "blocked-evaluation", "severity": "low"})()
            triage.write(options)
            self.assertIn("**interoperability**", output.read_text(encoding="utf-8"))
            with self.assertRaises(FileExistsError):
                triage.write(options)

    def test_no_issue_is_invented_for_passing_results(self):
        report = reporting.Report("linux", "x86_64")
        report.finish("pass", "removed")
        with self.assertRaisesRegex(ValueError, "no failure"):
            triage.draft(diagnostics.collect(report.data))
