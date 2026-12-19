"""Regression checks for the release candidate's Cargo notice selection."""

import tempfile
import unittest
from pathlib import Path

import candidate


def package(root, name, version):
    return {"manifest_path": str(root / "Cargo.toml"), "license_file": None,
            "name": name, "version": version}


class CandidateTransportScopeTests(unittest.TestCase):
    def test_http_metadata_requires_deployment_files_and_matching_build_record(self):
        from candidate_archive import HTTP_FILES, HTTP_SCOPE, STDIO_SCOPE, validate_transport_scope

        files = {name: (b"fixture", 0o644) for name in HTTP_FILES}
        files["BUILD.txt"] = (b"MCP 2026-07-28 stdio and Streamable HTTP tools subset\n", 0o644)
        validate_transport_scope(HTTP_SCOPE, files)
        with self.assertRaisesRegex(ValueError, "historical stdio scope"):
            validate_transport_scope(STDIO_SCOPE, files)
        files.pop("examples/gateway-http.json")
        with self.assertRaisesRegex(ValueError, "missing HTTP deployment files"):
            validate_transport_scope(HTTP_SCOPE, files)
        files = {name: (b"fixture", 0o644) for name in HTTP_FILES}
        files["BUILD.txt"] = (b"MCP 2026-07-28 stdio tools subset\n", 0o644)
        with self.assertRaisesRegex(ValueError, "HTTP build record mismatch"):
            validate_transport_scope(HTTP_SCOPE, files)
        validate_transport_scope(STDIO_SCOPE, {"BUILD.txt": files["BUILD.txt"]})


class CargoNoticeTests(unittest.TestCase):
    def test_notices_in_crate_are_preferred(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            expected = [root / "Apache-LICENSE", root / "MIT-LICENSE"]
            for path in expected:
                path.touch()
            (root / "LICENSE-temp").mkdir()
            self.assertEqual(candidate.cargo_notice_files(package(root, "yaml-rust2", "0.13.2")),
                             expected)

    def test_matching_upstream_versions_have_vendored_notices(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for (name, version), notice in candidate.UPSTREAM_CARGO_LICENSES.items():
                with self.subTest(name=name, version=version):
                    paths = candidate.cargo_notice_files(package(root, name, version))
                    self.assertEqual(paths, [candidate.ROOT / "third-party" / notice])
                    self.assertGreater(len(candidate.load_file(paths[0])), 0)

    def test_missing_notice_blocks_unreviewed_version(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            with self.assertRaisesRegex(ValueError, "missing upstream license notice"):
                candidate.cargo_notice_files(package(root, "jsonschema-regex", "0.64.2"))
