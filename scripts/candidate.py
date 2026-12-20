"""Build and verify a private Writwell candidate from the locked local build."""
import argparse
import gzip
import hashlib
import io
import json
import platform
import re
import stat
import subprocess
import tarfile
import tempfile
import zipfile
from datetime import datetime, timezone
from pathlib import Path, PurePosixPath

from candidate_archive import HTTP_SCOPE, inspect_archive
from preview_package import Blocked, regular

ROOT = Path(__file__).resolve().parent.parent
MAX_BYTES = 128 * 1024 * 1024
MAX_FILES = 1024
MANIFEST = "MANIFEST.json"
PROTOCOL = "2026-07-28"
UPSTREAM_CARGO_LICENSES = {
    ("jsonschema-regex", "0.64.1"): "jsonschema/LICENSE",
    ("jsonschema-value", "0.64.1"): "jsonschema/LICENSE",
    ("uuid-simd", "0.8.0"): "simd/LICENSE",
    ("vsimd", "0.8.0"): "simd/LICENSE",
}
CARGO_NOTICE_NAME = re.compile(
    r"^(?:(?:LICENSE|LICENCE|COPYING|COPYRIGHT|NOTICE)(?:[._-].*|$)|(?:MIT|Apache)-LICENSE)$",
    re.I,
)

def run(*arguments):
    if arguments[0] == "pnpm" and platform.system() == "Windows":
        arguments = ("pnpm.cmd", *arguments[1:])
    return subprocess.check_output(arguments, cwd=ROOT, text=True).strip()


def sha(data):
    return hashlib.sha256(data).hexdigest()


def json_bytes(data):
    return (json.dumps(data, indent=2, sort_keys=True) + "\n").encode()


def target():
    name = {"Windows": "windows", "Linux": "linux"}.get(platform.system())
    if name is None or platform.machine().lower() not in {"amd64", "x86_64"}:
        raise ValueError("candidates are defined for Windows and Linux x86_64")
    triple = "x86_64-pc-windows-msvc" if name == "windows" else "x86_64-unknown-linux-gnu"
    return name, triple


def load_file(path):
    if path.is_symlink() or not path.is_file() or path.stat().st_size > MAX_BYTES:
        raise ValueError(f"unexpected package source file {path}")
    return path.read_bytes()


def declared_cargo_licenses(triple):
    graph = json.loads(run("cargo", "metadata", "--locked", "--offline", "--format-version", "1",
                           "--filter-platform", triple))
    packages = {package["id"]: package for package in graph["packages"]}
    nodes = {node["id"]: node["deps"] for node in graph["resolve"]["nodes"]}
    root = next(package["id"] for package in graph["packages"]
                if package["name"] == "writwell-cli" and package["source"] is None)
    queue = [root]
    visited = set()
    while queue:
        identifier = queue.pop()
        if identifier in visited:
            continue
        visited.add(identifier)
        queue.extend(edge["pkg"] for edge in nodes[identifier]
                     if any(kind["kind"] != "dev" for kind in edge["dep_kinds"]))
    return sorted((packages[identifier] for identifier in visited if packages[identifier]["source"]),
                  key=lambda package: (package["name"], package["version"]))


def cargo_notice_files(package):
    name, version = package["name"], package["version"]
    parent = Path(package["manifest_path"]).parent
    candidates = {path for path in parent.iterdir()
                  if path.is_file() and CARGO_NOTICE_NAME.fullmatch(path.name)}
    if package["license_file"]:
        candidates.add(parent / package["license_file"])
    fallback = UPSTREAM_CARGO_LICENSES.get((name, version))
    if not candidates and fallback:
        candidates.add(ROOT / "third-party" / fallback)
    if not candidates:
        raise ValueError(f"missing upstream license notice for {name} {version}")
    return sorted(candidates)


def notices(entries, triple):
    inventory = []
    for package in declared_cargo_licenses(triple):
        name, version = package["name"], package["version"]
        paths = []
        for path in cargo_notice_files(package):
            location = f"notices/rust/{name}-{version}/{path.name}"
            entries[location] = (load_file(path), 0o644)
            paths.append(location)
        inventory.append({"ecosystem": "cargo", "name": name, "version": version,
                          "license": package["license"], "notices": paths})
    for name in ("react", "react-dom", "scheduler", "vite"):
        if name == "scheduler":
            react_dom = (ROOT / "frontend/node_modules/react-dom").resolve()
            directory = (react_dom.parent / "scheduler").resolve()
        else:
            directory = (ROOT / "frontend/node_modules" / name).resolve()
        metadata = json.loads((directory / "package.json").read_text(encoding="utf-8"))
        paths = []
        for file in sorted(directory.iterdir()):
            if file.is_file() and re.match(r"^(LICENSE|LICENCE|COPYING|NOTICE)([._-].*|$)", file.name, re.I):
                location = f"notices/javascript/{name}/{file.name}"
                entries[location] = (load_file(file), 0o644)
                paths.append(location)
        if not paths:
            raise ValueError(f"missing upstream license notice for {name}")
        inventory.append({"ecosystem": "npm", "name": name, "version": metadata["version"],
                          "license": metadata.get("license"), "notices": paths})
    entries["notices/dependencies.json"] = (json_bytes(inventory), 0o644)


def archive_bytes(entries, os_name):
    output = io.BytesIO()
    if os_name == "windows":
        with zipfile.ZipFile(output, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
            for name, (data, mode) in sorted(entries.items()):
                info = zipfile.ZipInfo(name)
                info.create_system = 3
                info.external_attr = (stat.S_IFREG | mode) << 16
                archive.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
    else:
        with gzip.GzipFile(fileobj=output, mode="wb", compresslevel=9, mtime=0) as compressed:
            with tarfile.open(fileobj=compressed, mode="w", format=tarfile.USTAR_FORMAT) as archive:
                for name, (data, mode) in sorted(entries.items()):
                    info = tarfile.TarInfo(name)
                    info.size, info.mode = len(data), mode
                    archive.addfile(info, io.BytesIO(data))
    return output.getvalue()


def source_file(path, commit, dirty):
    # A clean build packages tracked text from the identified commit without checkout EOL conversion.
    if dirty:
        return load_file(path)
    name = path.relative_to(ROOT).as_posix()
    return subprocess.check_output(("git", "cat-file", "blob", f"{commit}:{name}"), cwd=ROOT)


def build(args):
    os_name, triple = target()
    dirty = bool(run("git", "status", "--porcelain", "--untracked-files=no"))
    if dirty and not args.working_tree:
        raise ValueError("candidate requires a clean tracked checkout")
    commit = run("git", "rev-parse", "HEAD")
    timestamp = int(run("git", "show", "-s", "--format=%ct", "HEAD"))
    binary = "writwell.exe" if os_name == "windows" else "writwell"
    executable = ROOT / "target" / "release" / binary
    version = run(str(executable), "--version").removeprefix("writwell ")
    entries = {binary: (load_file(executable), 0o755)}
    assets = ROOT / "frontend" / "dist"
    entries["workstation/index.html"] = (load_file(assets / "index.html"), 0o644)
    for file in (assets / "assets").iterdir():
        if not re.fullmatch(r"[A-Za-z0-9._-]+\.(?:js|css|svg|woff2)", file.name):
            raise ValueError(f"unsupported workstation asset {file.name}")
        entries[f"workstation/assets/{file.name}"] = (load_file(file), 0o644)
    for path in sorted((ROOT / "contracts/examples").glob("*.yaml")):
        entries[f"examples/{path.name}"] = (source_file(path, commit, dirty), 0o644)
    for name, path in {
        "INSTALL.md": ROOT / "docs/release/install.md",
        "examples/demo.py": ROOT / "scripts/candidate_demo.py",
        "examples/preview-guide.md": ROOT / "docs/release/preview/toolkit.md",
        "examples/candidates.json": ROOT / "docs/release/preview/candidates.json",
        "examples/candidates.md": ROOT / "docs/release/preview/candidates.md",
        "examples/diagnostics.md": ROOT / "docs/release/preview/diagnostics.md",
        "examples/triage.md": ROOT / "docs/release/preview/triage.md",
        "examples/sensitive-transfer.json": ROOT / "verification/examples/sensitive-transfer.json",
        "examples/http-deployment.md": ROOT / "docs/release/http-deployment.md",
        "examples/operational-maintenance.md": ROOT / "docs/specifications/operational-maintenance.md",
        "examples/gateway-http.json": ROOT / "deployment/gateway-http.json",
    }.items():
        entries[name] = (source_file(path, commit, dirty), 0o644)
    for name in ("preview.py", "preview_package.py", "preview_report.py", "preview_state.py", "preview_run.py",
                 "candidate_registry.py", "candidate_archive.py", "preview_diagnostics.py", "preview_triage.py"):
        entries[f"examples/{name}"] = (source_file(ROOT / "scripts" / name, commit, dirty), 0o644)
    notices(entries, triple)
    identity = f"writwell-{version}-{commit[:12]}-{os_name}-x86_64"
    entries["BUILD.txt"] = (
        (f"Writwell private candidate {identity}\nCommit {commit}\nTarget {triple}\n"
         f"MCP {PROTOCOL} stdio and Streamable HTTP tools subset\nDependency inventory notices/dependencies.json\n").encode(),
        0o644,
    )
    manifest = {
        "format": "writwell.candidate/v1", "product": "Writwell", "version": version,
        "identity": identity, "git_commit": commit, "working_tree": dirty,
        "source_timestamp": datetime.fromtimestamp(timestamp, timezone.utc).isoformat(),
        "target": triple, "protocol": PROTOCOL, "entrypoint": binary,
        "notices": "notices/dependencies.json",
        "scope": HTTP_SCOPE,
        "toolchains": {"rust": run("rustc", "--version"), "node": run("node", "--version"),
                       "pnpm": run("pnpm", "--version"), "packaging": platform.python_version()},
        "lockfiles": {path: sha(load_file(ROOT / path)) for path in
                      ("Cargo.lock", "frontend/pnpm-lock.yaml", "integration/mcp/pnpm-lock.yaml")},
        "files": {name: {"sha256": sha(data), "size": len(data), "mode": format(mode, "04o")}
                  for name, (data, mode) in sorted(entries.items())},
    }
    entries[MANIFEST] = (json_bytes(manifest), 0o644)
    data = archive_bytes(entries, os_name)
    args.output.mkdir(parents=True, exist_ok=True)
    artifact = args.output / (identity + (".zip" if os_name == "windows" else ".tar.gz"))
    artifact.write_bytes(data)
    artifact.with_name(artifact.name + ".sha256").write_text(
        f"{sha(data)}  {artifact.name}\n", encoding="ascii", newline="\n")
    print(json.dumps({"artifact": artifact.name, "size": len(data), "sha256": sha(data),
                      "commit": commit, "target": triple, "files": len(entries)}))


def verify(args):
    source = args.archive.absolute()
    expected = args.sha256
    if expected is None:
        checksum = source.with_name(source.name + ".sha256")
        if regular(checksum).st_size > 512:
            raise ValueError("oversized candidate checksum")
        with checksum.open("rb") as stream:
            line = stream.read(513).decode("ascii").strip().split()
        if len(line) != 2 or line[1] != source.name:
            raise ValueError("checksum filename does not match")
        expected = line[0]
    package = inspect_archive(source, expected, args.commit, require_clean=bool(args.commit))
    if args.extract:
        parent = args.extract.resolve()
        parent.mkdir(parents=True, exist_ok=True)
        destination = Path(tempfile.mkdtemp(prefix="writwell-candidate-", dir=parent))
        for name, (data, mode) in package.entries.items():
            file = destination.joinpath(*PurePosixPath(name).parts)
            file.parent.mkdir(parents=True, exist_ok=True)
            with file.open("xb") as stream:
                stream.write(data)
            file.chmod(mode)
        print(destination)
    else:
        result = package.results()
        if args.sha256 is None:
            result["integrity"] = "matches-adjacent-checksum"
        print(json.dumps(result))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(required=True)
    create = commands.add_parser("build")
    create.add_argument("--output", required=True, type=Path)
    create.add_argument("--working-tree", action="store_true",
                        help="mark a development-only archive built from tracked edits")
    create.set_defaults(handler=build)
    check = commands.add_parser("verify")
    check.add_argument("archive", type=Path)
    check.add_argument("--extract", type=Path)
    check.add_argument("--sha256")
    check.add_argument("--commit")
    check.set_defaults(handler=verify)
    args = parser.parse_args()
    try:
        args.handler(args)
    except (Blocked, ValueError, OSError, KeyError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"candidate check failed: {error}\n")


if __name__ == "__main__":
    main()
