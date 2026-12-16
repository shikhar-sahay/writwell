"""Registry and archive admission regressions with disposable synthetic bytes."""

import gzip
import io
import stat
import tarfile
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

import candidate_archive as archive
import candidate_registry as registry


def windows_zip(rows):
    output = io.BytesIO()
    with zipfile.ZipFile(output, "w") as zipped:
        for name, data, mode in rows:
            entry = zipfile.ZipInfo(name)
            entry.create_system = 3
            entry.external_attr = mode << 16
            zipped.writestr(entry, data)
    return output.getvalue()


class RegistryTests(unittest.TestCase):
    def registry(self):
        return registry.read_json(registry.DEFAULT)

    def test_historical_entries_preserve_immutable_roles(self):
        rows = registry.validate(self.registry())
        self.assertEqual(len(rows), 4)
        self.assertEqual(rows["rc02-windows"]["engineering_status"], "frozen-reviewed")
        self.assertEqual(rows["preview01-windows"]["supersedes"]["id"], "rc02-windows")
        self.assertTrue(all(registry.trust(row)["owner_distribution_approval"] == "not-authorized"
                            for row in rows.values()))

    def test_registry_rejects_duplicates_unknown_status_and_unbacked_attestation(self):
        for field, value in (("id", "rc02-windows"), ("archive_sha256", "abcdef"),
                             ("engineering_status", "approved"), ("signed_build_attestation", "verified")):
            with self.subTest(field=field):
                data = self.registry()
                data["candidates"][2][field] = value
                with self.assertRaises(ValueError):
                    registry.validate(data)

    def test_supersession_must_point_backward_to_same_platform(self):
        for target in ("rc02-ubuntu", "preview01-windows", "preview01-ubuntu", "unknown-build"):
            with self.subTest(target=target):
                data = self.registry()
                data["candidates"][2]["supersedes"]["id"] = target
                with self.assertRaisesRegex(ValueError, "supersession"):
                    registry.validate(data)

    def test_strict_json_rejects_duplicate_keys_limits_and_bad_numbers(self):
        for data in (b'{"outer":{"id":1,"id":2}}', b'[NaN]', b'[' * 2000 + b']' * 2000):
            with self.subTest(length=len(data)), self.assertRaises(ValueError):
                registry.strict_json(data)
        with self.assertRaisesRegex(ValueError, "size"):
            registry.strict_json(b" " * 17, 16)

    def test_separate_trust_classification(self):
        registered = registry.registry(registry.DEFAULT)["preview01-windows"]
        self.assertEqual(registry.trust(registered)["ci_provenance"], "recorded-only")
        self.assertEqual(registry.trust(registered)["signed_build_attestation"], "unavailable")
        self.assertEqual(registry.trust(None)["ci_provenance"], "unavailable")


class ArchiveTests(unittest.TestCase):
    def test_zip_rejects_unsafe_names_links_and_duplicates(self):
        regular = stat.S_IFREG | 0o644
        cases = [
            [("../outside.txt", b"fixture", regular)],
            [("/outside.txt", b"fixture", regular)],
            [("examples/aux.txt", b"fixture", regular)],
            [("examples/link.txt", b"fixture", stat.S_IFLNK | 0o644)],
            [("MANIFEST.json", b"{}", regular), ("manifest.json", b"{}", regular)],
        ]
        for entries in cases:
            with self.subTest(name=entries[0][0]), self.assertRaises(ValueError):
                archive.read_zip(windows_zip(entries), archive.Inventory())

    def test_parent_collisions_and_directory_aliases_are_rejected(self):
        for names in (("examples", "examples/a.txt"), ("Examples/a.txt", "examples/b.txt")):
            inventory = archive.Inventory()
            for name in names:
                inventory.read(name, 1, 0o644, lambda _: b"a")
            with self.subTest(names=names), self.assertRaises(ValueError):
                inventory.validate_tree()

    def test_tar_rejects_unsafe_header_before_expanding_body(self):
        for kind in (tarfile.SYMTYPE, tarfile.LNKTYPE, tarfile.XHDTYPE):
            item = tarfile.TarInfo("examples/test.txt")
            item.type = kind
            item.size = 256
            data = gzip.compress(item.tobuf(format=tarfile.USTAR_FORMAT))
            with self.subTest(kind=kind), self.assertRaisesRegex(ValueError, "entry type"):
                archive.read_tar(data, archive.Inventory())

    def test_archive_entry_and_digest_limits_fail_closed(self):
        with patch.object(archive, "MAX_PACKAGE", 4):
            with self.assertRaisesRegex(ValueError, "size"):
                archive.Inventory().read("test.txt", 5, 0o644, lambda _: self.fail("entry was read"))
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "candidate.zip"
            path.write_bytes(b"fixture")
            with self.assertRaisesRegex(ValueError, "digest"):
                archive.inspect_archive(path, "0" * 64)

    def test_notice_inventory_rejects_missing_and_unreferenced_files(self):
        row = b'[{"ecosystem":"npm","name":"package","version":"1","license":"MIT","notices":["notices/javascript/package/LICENSE"]}]'
        path = "notices/javascript/package/LICENSE"
        archive.validate_notices({archive.NOTICES: (row, 0o644), path: (b"notice", 0o644)})
        for files in ({archive.NOTICES: (row, 0o644)},
                      {archive.NOTICES: (row, 0o644), path: (b"notice", 0o644),
                       "notices/extra": (b"unreferenced", 0o644)}):
            with self.assertRaises(ValueError):
                archive.validate_notices(files)
