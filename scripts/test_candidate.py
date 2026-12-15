"""Regression checks for the release candidate's Cargo notice selection."""

import tempfile
import unittest
from pathlib import Path

import candidate


def package(root, name, version):
    return {"manifest_path": str(root / "Cargo.toml"), "license_file": None,
            "name": name, "version": version}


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
