"""Verify an extracted engineering candidate before starting a synthetic run."""

import hashlib
import json
import os
import platform
import re
import socket
import stat
import subprocess
import sys
import tarfile
import tempfile
import zipfile
from pathlib import Path, PurePosixPath


PROTOCOL = "2026-07-28"
MAX_PACKAGE = 128 * 1024 * 1024
MAX_MANIFEST = 512 * 1024
MAX_FILES = 1024
HEX = re.compile(r"[0-9a-f]{64}")
COMMIT = re.compile(r"[0-9a-f]{40}")
VERSION = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+(?:-[a-z0-9.]+)?")
DEVICES = {"con", "prn", "aux", "nul", "conin$", "conout$"} | {
    f"{prefix}{i}" for prefix in ("com", "lpt") for i in range(1, 10)
}


class Blocked(Exception):
    """A stable, shareable failure category without raw process output."""


def require(condition, category):
    if not condition:
        raise Blocked(category)


def digest(stream):
    return hashlib.file_digest(stream, "sha256").hexdigest()


def regular(path):
    info = path.lstat()
    require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1 and not redirected(info), "unsafe_file")
    return info


def redirected(info):
    reparse = getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 0x400)
    return bool(stat.S_ISLNK(info.st_mode) or getattr(info, "st_file_attributes", 0) & reparse)


def bounded_json(stream):
    data = stream.read(MAX_MANIFEST + 1)
    require(len(data) <= MAX_MANIFEST, "manifest_limit")
    def unique(pairs):
        result = dict(pairs)
        require(len(result) == len(pairs), "manifest_duplicate")
        return result
    return json.loads(data, object_pairs_hook=unique)


def archive_manifest(path, expected_digest):
    require(bool(HEX.fullmatch(expected_digest)), "expected_digest")
    require(regular(path).st_size <= MAX_PACKAGE, "archive_limit")
    with path.open("rb") as archive:
        require(digest(archive) == expected_digest, "archive_digest")
        archive.seek(0)
        if path.name.endswith(".zip"):
            with zipfile.ZipFile(archive) as package:
                names = package.namelist()
                require(len(names) <= MAX_FILES and names.count("MANIFEST.json") == 1, "archive_manifest")
                with package.open("MANIFEST.json") as stream:
                    return bounded_json(stream)
        require(path.name.endswith(".tar.gz"), "archive_format")
        with tarfile.open(fileobj=archive, mode="r|gz") as package:
            for index, entry in enumerate(package):
                require(index < MAX_FILES and entry.size <= MAX_PACKAGE, "archive_limit")
                if entry.name == "MANIFEST.json":
                    require(entry.isfile() and entry.size <= MAX_MANIFEST, "archive_manifest")
                    with package.extractfile(entry) as stream:
                        return bounded_json(stream)
    raise Blocked("archive_manifest")


def manifest_path(root, name):
    parts = PurePosixPath(name).parts
    require(parts and "/".join(parts) == name and all(
        re.fullmatch(r"[a-zA-Z0-9._-]+", part) and not part.endswith(".")
        and part.lower().split(".")[0] not in DEVICES for part in parts
    ), "unsafe_manifest_path")
    for index in range(1, len(parts)):
        info = root.joinpath(*parts[:index]).lstat()
        require(stat.S_ISDIR(info.st_mode) and not redirected(info), "unsafe_manifest_path")
    return root.joinpath(*parts)


def require_manifest_tree(root, files):
    expected = {PurePosixPath(name) for name in (*files, "MANIFEST.json")}
    directories = {parent for file in expected for parent in file.parents}
    pending = [root]
    while pending:
        directory = pending.pop()
        with os.scandir(directory) as entries:
            for entry in entries:
                path = Path(entry.path)
                relative = PurePosixPath(path.relative_to(root).as_posix())
                info = path.lstat()
                require(not redirected(info), "unsafe_file")
                if stat.S_ISDIR(info.st_mode):
                    require(relative in directories, "unexpected_package_file")
                    pending.append(path)
                else:
                    require(relative in expected, "unexpected_package_file")


def verify(root, archive, expected_commit, expected_digest, target):
    require(bool(COMMIT.fullmatch(expected_commit)), "expected_commit")
    manifest = archive_manifest(archive, expected_digest)
    require(regular(root / "MANIFEST.json").st_size <= MAX_MANIFEST, "manifest_limit")
    with (root / "MANIFEST.json").open("rb") as stream:
        require(bounded_json(stream) == manifest, "extracted_manifest")
    require(manifest["format"] == "writwell.candidate/v1" and manifest["product"] == "Writwell"
            and manifest["git_commit"] == expected_commit and manifest["working_tree"] is False
            and manifest["protocol"] == PROTOCOL and manifest["target"] == target, "candidate_identity")
    executable = "writwell.exe" if target.endswith("windows-msvc") else "writwell"
    version = manifest["version"]
    require(bool(VERSION.fullmatch(version)), "candidate_identity")
    operating_system = "windows" if executable.endswith(".exe") else "linux"
    identity = f"writwell-{version}-{expected_commit[:12]}-{operating_system}-x86_64"
    require(manifest["identity"] == identity and manifest["entrypoint"] == executable, "candidate_identity")
    files = manifest["files"]
    required = {executable, "workstation/index.html", "examples/demo.py", "examples/preview.py",
                "examples/preview_package.py", "examples/preview_run.py", "examples/preview_state.py",
                "examples/preview_report.py", "examples/preview-guide.md", "examples/sensitive-transfer.json", "notices/dependencies.json"}
    require(required <= files.keys() and len(files) <= MAX_FILES
            and len({name.casefold() for name in files}) == len(files), "required_files")
    total = 0
    for name, expectation in files.items():
        file = manifest_path(root, name)
        info = regular(file)
        total += info.st_size
        require(total <= MAX_PACKAGE and info.st_size == expectation["size"], "file_size")
        if target.endswith("linux-gnu"):
            require(stat.S_IMODE(info.st_mode) == int(expectation["mode"], 8), "file_mode")
        with file.open("rb") as stream:
            require(digest(stream) == expectation["sha256"], "file_digest")
    require_manifest_tree(root, files)
    return {"identity": identity, "commit": expected_commit, "archive_sha256": expected_digest, "files": len(files)}


def host():
    system = {"win32": "windows", "linux": "linux"}.get(sys.platform, "other")
    architecture = "x86_64" if platform.machine().lower() in {"amd64", "x86_64"} else "other"
    target = {"windows": "x86_64-pc-windows-msvc", "linux": "x86_64-unknown-linux-gnu"}.get(system)
    return system, architecture, target


def native_libraries(system):
    if system == "windows":
        import ctypes
        # Restrict dependency probing to the Windows system directory.
        ctypes.WinDLL("vcruntime140.dll", winmode=0x800)
        ctypes.WinDLL("ucrtbase.dll", winmode=0x800)
    else:
        name, version = platform.libc_ver()
        require(name == "glibc" and tuple(map(int, version.split(".")[:2])) >= (2, 39), "glibc")
        import ctypes
        ctypes.CDLL("libgcc_s.so.1")


def temporary_state():
    with tempfile.TemporaryDirectory(prefix="writwell-doctor-") as directory:
        path = Path(directory, "probe")
        path.write_bytes(b"preview")
        require(path.read_bytes() == b"preview", "temporary_state")
        if os.name != "nt":
            require(not (Path(directory).stat().st_mode & 0o077), "temporary_permissions")


def loopback_port():
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as listener:
        listener.bind(("127.0.0.1", 0))
        listener.listen(1)


def version_probe(binary, working_directory):
    process = subprocess.run([binary, "--version"], cwd=working_directory, stdin=subprocess.DEVNULL,
                             stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=10, check=False)
    require(process.returncode == 0 and re.fullmatch(rb"writwell [0-9a-z.-]+\r?\n", process.stdout),
            "binary_start")
