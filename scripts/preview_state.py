"""Manage disposable, runner-owned preview workspaces."""

import contextlib
import json
import os
import re
import stat
import tempfile
from pathlib import Path

from preview_package import Blocked, redirected, regular, require


PREFIX = "writwell-preview-"
NAME = re.compile(PREFIX + r"[a-z0-9_]{8}")
MARKER = ".writwell-preview"
LOCK = ".owner-lock"
MAX_ENTRIES = 256
MAX_BYTES = 32 * 1024 * 1024


def parent():
    return Path(tempfile.gettempdir()).resolve(strict=True)


def identity(path):
    info = path.lstat()
    require(stat.S_ISDIR(info.st_mode) and not redirected(info), "unsafe_workspace")
    if os.name != "nt":
        require(info.st_uid == os.geteuid() and not info.st_mode & 0o077, "workspace_permissions")
    return info.st_dev, info.st_ino


def create():
    root = Path(tempfile.mkdtemp(prefix=PREFIX, dir=parent()))
    instance = identity(root)
    # Publish the marker last. A partial initialization cannot be attached.
    with (root / LOCK).open("xb") as stream:
        stream.write(b"\0")
    with (root / MARKER).open("x", encoding="ascii") as stream:
        json.dump({"format": 1, "fixture": "synthetic", "run": root.name}, stream)
    return root, instance


def check(root, instance=None):
    require(root.parent == parent() and bool(NAME.fullmatch(root.name)), "unsafe_workspace")
    actual = identity(root)
    require(instance is None or instance == actual, "replaced_workspace")
    require(regular(root / MARKER).st_size <= 256, "workspace_marker")
    require(json.loads((root / MARKER).read_text(encoding="ascii")) ==
            {"format": 1, "fixture": "synthetic", "run": root.name}, "workspace_marker")
    return actual


def locate(name):
    require(bool(NAME.fullmatch(name)), "unsafe_workspace")
    root = parent() / name
    check(root)
    return root


@contextlib.contextmanager
def lock_file(path):
    regular(path)
    with path.open("r+b") as stream:
        try:
            if os.name == "nt":
                import msvcrt
                msvcrt.locking(stream.fileno(), msvcrt.LK_NBLCK, 1)
            else:
                import fcntl
                fcntl.flock(stream, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError as error:
            raise Blocked("workspace_busy") from error
        yield


@contextlib.contextmanager
def locked(root, instance=None):
    actual = check(root, instance)
    require(regular(root / LOCK).st_size == 1, "workspace_lock")
    with lock_file(root / LOCK):
        check(root, actual)
        yield actual


def bounded_tree(root, *, live=False):
    pending = [(root, 0)]
    directories = []
    files = []
    size = 0
    entries = 0
    while pending:
        directory, depth = pending.pop()
        require(depth <= 8, "workspace_limit")
        try:
            children = os.scandir(directory)
        except FileNotFoundError:
            if live and directory != root:
                continue
            raise
        with children:
            for child in children:
                entries += 1
                require(entries <= MAX_ENTRIES, "workspace_limit")
                path = Path(child.path)
                # On Windows a directory entry does not report the hard-link count.
                try:
                    info = path.lstat()
                except FileNotFoundError:
                    if live:
                        continue
                    raise
                require(not redirected(info), "unsafe_workspace_entry")
                if stat.S_ISDIR(info.st_mode):
                    directories.append(path)
                    pending.append((path, depth + 1))
                else:
                    require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1, "unsafe_workspace_entry")
                    size += info.st_size
                    require(size <= MAX_BYTES, "workspace_limit")
                    files.append(path)
    return files, sorted(directories, key=lambda path: len(path.parts), reverse=True)


def within(root, path):
    for ancestor in path.relative_to(root).parents:
        info = root.joinpath(ancestor).lstat()
        require(stat.S_ISDIR(info.st_mode) and not redirected(info), "unsafe_workspace_entry")


def cleanup(root, instance=None):
    with locked(root, instance) as actual:
        files, directories = bounded_tree(root)
        owners = [file for file in files if file.name == ".writwell-owner"]
        require(identity(root) == actual, "replaced_workspace")
        with contextlib.ExitStack() as locks:
            for file in owners:
                within(root, file)
                locks.enter_context(lock_file(file))
            for file in files:
                if file not in (root / MARKER, root / LOCK, *owners):
                    within(root, file)
                    regular(file)
                    file.unlink()
        for file in owners:
            within(root, file)
            regular(file)
            file.unlink()
        for directory in directories:
            within(root, directory)
            require(not redirected(directory.lstat()), "unsafe_workspace_entry")
            directory.rmdir()
        (root / MARKER).unlink()
    require(identity(root) == actual, "replaced_workspace")
    (root / LOCK).unlink()
    root.rmdir()
