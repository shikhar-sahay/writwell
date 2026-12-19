"""Inspect bounded candidate archives without executing or extracting their contents."""

import gzip
import hashlib
import io
import re
import stat
import struct
import tarfile
import zipfile
import zlib
from dataclasses import dataclass
from datetime import datetime
from pathlib import PurePosixPath

from candidate_registry import (
    CONTENTS, PLATFORMS, PROTOCOL, build_identity, fields, matches, require, strict_json,
)
from preview_package import COMMIT, DEVICES, HEX, MAX_FILES, MAX_PACKAGE, VERSION, regular


MANIFEST = "MANIFEST.json"
NOTICES = "notices/dependencies.json"
STDIO_SCOPE = "Local stdio tools mediation and authenticated IPv4 loopback workstation"
HTTP_SCOPE = "Stdio and Streamable HTTP tools mediation with authenticated IPv4 loopback interfaces"
HTTP_FILES = {"examples/http-deployment.md", "examples/gateway-http.json", "examples/http-synthetic.yaml"}
BASE_FILES = {"INSTALL.md", "BUILD.txt", "workstation/index.html", NOTICES,
              "examples/demo.py", "examples/sensitive-transfer.json"}
PREVIEW_1_FILES = {"examples/" + name for name in
                   ("preview.py", "preview_package.py", "preview_state.py", "preview_report.py", "preview_run.py")}
PREVIEW_2_FILES = {"examples/" + name for name in
                   ("candidate_registry.py", "candidate_archive.py", "preview_diagnostics.py", "preview_triage.py")}
COMPONENT = re.compile(r"[A-Za-z0-9._-]{1,110}")
ASSET = re.compile(r"workstation/assets/[A-Za-z0-9._-]+\.(js|css|svg|woff2)")
LABEL = re.compile(r"[A-Za-z0-9._+-]{1,100}")
ZIP_END = struct.Struct("<4s4H2IH")


def sha(data):
    return hashlib.sha256(data).hexdigest()


def valid_path(name):
    parts = PurePosixPath(name).parts
    return (0 < len(parts) <= 8 and len(name) <= 255 and "/".join(parts) == name
            and all(COMPONENT.fullmatch(part) and not part.endswith(".")
                    and part.split(".", 1)[0].lower() not in DEVICES for part in parts))


class Inventory:
    def __init__(self):
        self.files = {}
        self.spellings = set()
        self.size = 0

    def read(self, name, size, mode, reader):
        require(len(self.files) < MAX_FILES and valid_path(name), "unsafe package path or entry limit")
        require(name.casefold() not in self.spellings, "duplicate package path")
        require(0 <= size <= MAX_PACKAGE - self.size and mode in {0o644, 0o755}, "unsafe entry size or mode")
        data = reader(size)
        require(len(data) == size, "truncated package entry")
        self.files[name] = data, mode
        self.spellings.add(name.casefold())
        self.size += size

    def validate_tree(self):
        directories = {}
        for name in self.files:
            for parent in list(PurePosixPath(name).parents)[:-1]:
                label = parent.as_posix()
                folded = label.casefold()
                require(folded not in self.spellings, "package directory collides with file")
                require(directories.setdefault(folded, label) == label, "ambiguous package directory")


def read_zip(data, inventory):
    require(len(data) >= ZIP_END.size, "incomplete ZIP archive")
    signature, disk, catalog_disk, local_count, count, size, offset, comment = ZIP_END.unpack_from(
        data, len(data) - ZIP_END.size)
    require(signature == b"PK\x05\x06" and disk == catalog_disk == comment == 0
            and 0 < count == local_count <= MAX_FILES and size <= 1024 * 1024
            and offset + size == len(data) - ZIP_END.size, "unsupported ZIP directory")
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        require(len(archive.infolist()) == count, "ZIP entry count mismatch")
        for item in archive.infolist():
            mode = item.external_attr >> 16
            require(item.orig_filename == item.filename and not item.flag_bits & 1 and stat.S_ISREG(mode)
                    and item.compress_type in {zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED}, "unsafe ZIP entry")
            with archive.open(item) as content:
                inventory.read(item.filename, item.file_size, stat.S_IMODE(mode), content.read)


def read_tar(data, inventory):
    with gzip.GzipFile(fileobj=io.BytesIO(data)) as expanded:
        while True:
            header = expanded.read(512)
            require(len(header) == 512, "truncated tar header")
            if header == bytes(512):
                padding = expanded.read(tarfile.RECORDSIZE + 1)
                require(512 <= len(padding) <= tarfile.RECORDSIZE and len(padding) % 512 == 0
                        and not any(padding), "invalid tar end padding")
                break
            # Limit interpretation to the exact writer format. PAX, sparse, links and GNU long names
            # are rejected before their bodies can be read or applied to another header.
            require(header[257:265] == b"ustar\0" + b"00" and header[156:157] in {b"0", b"\0"},
                    "unsupported tar entry type")
            item = tarfile.TarInfo.frombuf(header, "ascii", "strict")
            inventory.read(item.name, item.size, item.mode, expanded.read)
            size = (-item.size) % 512
            padding = expanded.read(size)
            require(len(padding) == size and not any(padding), "invalid tar entry padding")


def machine(data, platform):
    if platform == "windows":
        require(len(data) >= 64 and data[:2] == b"MZ", "invalid Windows executable header")
        offset = struct.unpack_from("<I", data, 60)[0]
        require(64 <= offset <= len(data) - 26 and data[offset:offset+4] == b"PE\0\0"
                and data[offset+4:offset+6] == b"\x64\x86"
                and data[offset+24:offset+26] == b"\x0b\x02", "invalid Windows executable architecture")
        return struct.unpack_from("<I", data, offset+8)[0]
    require(len(data) >= 64 and data.startswith(b"\x7fELF\x02\x01\x01") and data[18:20] == b"\x3e\x00",
            "invalid Linux executable architecture")
    return None


def validate_notices(files):
    rows = strict_json(files[NOTICES][0])
    require(isinstance(rows, list) and 0 < len(rows) <= MAX_FILES, "invalid dependency notice inventory")
    keys, referenced = set(), set()
    for row in rows:
        fields(row, ("ecosystem", "name", "version", "license", "notices"))
        name, version, paths = row["name"], row["version"], row["notices"]
        require(matches(LABEL, name) and matches(LABEL, version)
                and row["ecosystem"] in ("cargo", "npm")
                and (row["license"] is None or isinstance(row["license"], str) and 0 < len(row["license"]) <= 256),
                "invalid notice dependency identity")
        key = (row["ecosystem"], name, version)
        require(key not in keys and isinstance(paths, list) and 0 < len(paths) <= MAX_FILES,
                "duplicate dependency or missing license notice")
        keys.add(key)
        prefix = f"notices/rust/{name}-{version}/" if key[0] == "cargo" else f"notices/javascript/{name}/"
        for path in paths:
            require(isinstance(path, str) and path.startswith(prefix) and path in files and path not in referenced
                    and files[path][0], "missing, duplicated or empty license notice")
            referenced.add(path)
    require(referenced == {name for name in files if name.startswith("notices/") and name != NOTICES},
            "unreferenced package notice")


def validate_transport_scope(scope, files):
    require(scope in (STDIO_SCOPE, HTTP_SCOPE), "invalid transport scope")
    if scope == HTTP_SCOPE:
        require(HTTP_FILES <= files.keys(), "missing HTTP deployment files")
        expected = f"MCP {PROTOCOL} stdio and Streamable HTTP tools subset"
        require(expected.encode() in files["BUILD.txt"][0].splitlines(), "HTTP build record mismatch")
    else:
        require(not (HTTP_FILES & files.keys()), "HTTP files in historical stdio scope")


def validate_manifest(manifest, files, platform, commit, require_clean):
    fields(manifest, ("format", "product", "version", "identity", "git_commit", "working_tree", "source_timestamp",
                      "target", "protocol", "entrypoint", "notices", "scope", "toolchains", "lockfiles", "files"))
    triple, _, entry, _ = PLATFORMS[platform]
    require(manifest["format"] == CONTENTS and manifest["product"] == "Writwell"
            and matches(VERSION, manifest["version"]) and matches(COMMIT, manifest["git_commit"])
            and type(manifest["working_tree"]) is bool and (not require_clean or manifest["working_tree"] is False)
            and (commit is None or commit == manifest["git_commit"])
            and manifest["target"] == triple and manifest["protocol"] == PROTOCOL
            and manifest["entrypoint"] == entry and manifest["notices"] == NOTICES, "invalid package identity or schema")
    require(manifest["identity"] == build_identity(manifest["version"], manifest["git_commit"], platform),
            "embedded build identity mismatch")
    require(matches(re.compile(r"[0-9-]{10}T[0-9:]{8}\+00:00"), manifest["source_timestamp"]),
            "invalid build metadata")
    try:
        datetime.fromisoformat(manifest["source_timestamp"])
    except ValueError as error:
        raise ValueError("invalid package source timestamp") from error
    fields(manifest["toolchains"], ("rust", "node", "pnpm", "packaging"))
    require(all(isinstance(value, str) and 0 < len(value) <= 128 and value.isascii() and value.isprintable()
                for value in manifest["toolchains"].values()), "invalid toolchain metadata")
    fields(manifest["lockfiles"], ("Cargo.lock", "frontend/pnpm-lock.yaml", "integration/mcp/pnpm-lock.yaml"))
    require(all(matches(HEX, value) for value in manifest["lockfiles"].values()), "invalid lockfile digest")
    require(isinstance(manifest["files"], dict) and manifest["files"].keys() == files.keys()
            and BASE_FILES | {entry} <= files.keys(), "missing required files or inventory mismatch")
    require(any(ASSET.fullmatch(path) and path.endswith(".js") for path in files), "missing workstation JavaScript")
    for path, (data, mode) in files.items():
        require(path in BASE_FILES or path == entry or ASSET.fullmatch(path)
                or path.startswith(("examples/", "notices/")), "unexpected package file")
        item = manifest["files"][path]
        fields(item, ("sha256", "size", "mode"))
        require(type(item["size"]) is int and item["size"] == len(data) and item["sha256"] == sha(data)
                and item["mode"] == f"{mode:04o}" and mode == (0o755 if path == entry else 0o644),
                "package file digest, mode or size mismatch")
    if PREVIEW_1_FILES & files.keys():
        require(PREVIEW_1_FILES | {"examples/preview-guide.md"} <= files.keys(), "incomplete preview toolkit")
    if PREVIEW_2_FILES & files.keys():
        require(PREVIEW_1_FILES | PREVIEW_2_FILES | {"examples/preview-guide.md", "examples/candidates.json",
                "examples/candidates.md", "examples/diagnostics.md", "examples/triage.md"} <= files.keys(),
                "incomplete preview operations toolkit")
    build = files["BUILD.txt"][0].splitlines()
    require(len(build) >= 3 and build[:3] == [
        f"Writwell private candidate {manifest['identity']}".encode(),
        f"Commit {manifest['git_commit']}".encode(), f"Target {triple}".encode()], "build record mismatch")
    validate_transport_scope(manifest["scope"], files)
    validate_notices(files)


@dataclass
class Package:
    platform: str
    archive_digest: str
    manifest_digest: str
    manifest: dict
    entries: dict
    pe_timestamp: int | None

    @property
    def filename(self):
        return self.manifest["identity"] + PLATFORMS[self.platform][1]

    def results(self):
        paths = self.manifest["files"].keys()
        toolkit = "preview-02" if PREVIEW_2_FILES <= paths else ("preview-01" if PREVIEW_1_FILES <= paths else "legacy-demo")
        return {"sha256": self.archive_digest, "manifest_sha256": self.manifest_digest,
                "git_commit": self.manifest["git_commit"], "identity": self.manifest["identity"],
                "platform": self.platform, "files": len(paths), "preview_toolkit": toolkit,
                "working_tree_build": self.manifest["working_tree"],
                "integrity": "verified-against-expected-digest", "manifest": "internally-consistent"}


def inspect_archive(path, expected_digest, expected_commit=None, *, require_clean=True):
    require(matches(HEX, expected_digest) and (expected_commit is None or matches(COMMIT, expected_commit)),
            "expected digest or commit is invalid")
    require(regular(path).st_size <= MAX_PACKAGE, "archive size limit")
    with path.open("rb") as stream:
        data = stream.read(MAX_PACKAGE + 1)
    require(len(data) <= MAX_PACKAGE and sha(data) == expected_digest, "archive size or trusted digest mismatch")
    inventory = Inventory()
    try:
        if path.name.endswith(".zip"):
            platform = "windows"
            read_zip(data, inventory)
        elif path.name.endswith(".tar.gz"):
            platform = "ubuntu-24.04"
            read_tar(data, inventory)
        else:
            raise ValueError("unsupported candidate archive")
    except (zipfile.BadZipFile, tarfile.TarError, gzip.BadGzipFile, EOFError, UnicodeError, NotImplementedError,
            RuntimeError, zlib.error, struct.error) as error:
        raise ValueError("invalid archive encoding") from error
    inventory.validate_tree()
    require(MANIFEST in inventory.files, "missing package manifest")
    manifest_bytes, mode = inventory.files.pop(MANIFEST)
    require(mode == 0o644, "unexpected manifest mode")
    manifest = strict_json(manifest_bytes)
    validate_manifest(manifest, inventory.files, platform, expected_commit, require_clean)
    native = machine(inventory.files[manifest["entrypoint"]][0], platform)
    inventory.files[MANIFEST] = manifest_bytes, mode
    return Package(platform, expected_digest, sha(manifest_bytes), manifest, inventory.files, native)


def compare(left, right):
    a, b = left.manifest["files"], right.manifest["files"]
    changed = sorted(path for path in a.keys() & b.keys() if a[path] != b[path])
    same_source = left.manifest["git_commit"] == right.manifest["git_commit"]
    archive_match = left.archive_digest == right.archive_digest
    return {"left": left.results(), "right": right.results(), "same_source": same_source,
            "same_platform": left.platform == right.platform, "archive_match": archive_match,
            "manifest_match": left.manifest_digest == right.manifest_digest,
            "executable_sha256": {"left": a[left.manifest["entrypoint"]]["sha256"],
                                  "right": b[right.manifest["entrypoint"]]["sha256"]},
            "workstation_match": {key: row for key, row in a.items() if key.startswith("workstation/")}
                              == {key: row for key, row in b.items() if key.startswith("workstation/")},
            "build_metadata_changed": sorted(key for key in left.manifest
                                             if key != "files" and left.manifest[key] != right.manifest[key]),
            "pe_coff_timestamps": {"left": left.pe_timestamp, "right": right.pe_timestamp},
            "changed_files": changed, "left_only": sorted(a.keys() - b.keys()), "right_only": sorted(b.keys() - a.keys()),
            "independent_rebuild": "unestablished"}
