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
WINDOWS_DEVICES = {"con", "prn", "aux", "nul", *(
    f"{prefix}{index}" for prefix in ("com", "lpt") for index in range(1, 10)
)}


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
        entries[f"examples/{path.name}"] = (load_file(path), 0o644)
    for name, path in {
        "INSTALL.md": ROOT / "docs/release/install.md",
        "examples/demo.py": ROOT / "scripts/candidate_demo.py",
        "examples/preview-guide.md": ROOT / "docs/release/preview/toolkit.md",
        "examples/sensitive-transfer.json": ROOT / "verification/examples/sensitive-transfer.json",
    }.items():
        entries[name] = (load_file(path), 0o644)
    for name in ("preview.py", "preview_package.py", "preview_report.py", "preview_state.py", "preview_run.py"):
        entries[f"examples/{name}"] = (load_file(ROOT / "scripts" / name), 0o644)
    notices(entries, triple)
    identity = f"writwell-{version}-{commit[:12]}-{os_name}-x86_64"
    entries["BUILD.txt"] = (
        (f"Writwell private candidate {identity}\nCommit {commit}\nTarget {triple}\n"
         f"MCP {PROTOCOL} stdio tools subset\nDependency inventory notices/dependencies.json\n").encode(),
        0o644,
    )
    manifest = {
        "format": "writwell.candidate/v1", "product": "Writwell", "version": version,
        "identity": identity, "git_commit": commit, "working_tree": dirty,
        "source_timestamp": datetime.fromtimestamp(timestamp, timezone.utc).isoformat(),
        "target": triple, "protocol": PROTOCOL, "entrypoint": binary,
        "notices": "notices/dependencies.json",
        "scope": "Local stdio tools mediation and authenticated IPv4 loopback workstation",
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


def unpack(source):
    entries = {}
    total = 0

    def admit(name, size, mode, read):
        nonlocal total
        parts = PurePosixPath(name).parts
        if (len(entries) >= MAX_FILES or not parts or name != "/".join(parts)
                or not all(re.fullmatch(r"[A-Za-z0-9._-]+", part)
                           and part not in {".", ".."} and not part.endswith(".")
                           and part.split(".", 1)[0].lower() not in WINDOWS_DEVICES for part in parts)
                or name.casefold() in entries or total + size > MAX_BYTES or mode not in {0o644, 0o755}):
            raise ValueError("unsafe package entry")
        data = read()
        if len(data) != size:
            raise ValueError("package entry size mismatch")
        entries[name.casefold()] = (name, data, mode)
        total += size

    if source.name.endswith(".zip"):
        with zipfile.ZipFile(source) as archive:
            for item in archive.infolist():
                mode = item.external_attr >> 16
                if not stat.S_ISREG(mode):
                    raise ValueError("package entries must be regular files")
                admit(item.filename, item.file_size, stat.S_IMODE(mode), lambda: archive.read(item))
    elif source.name.endswith(".tar.gz"):
        with tarfile.open(source, "r:gz") as archive:
            for item in archive:
                if not item.isfile():
                    raise ValueError("package entries must be regular files")
                admit(item.name, item.size, item.mode, lambda: archive.extractfile(item).read())
    else:
        raise ValueError("unsupported candidate archive type")
    for name in entries:
        parents = PurePosixPath(name).parents
        if any(str(parent) in entries for parent in parents):
            raise ValueError("package file collides with a parent directory")
    return {name: (data, mode) for name, data, mode in entries.values()}


def verify(args):
    source = args.archive.resolve()
    checksum = source.with_name(source.name + ".sha256")
    if checksum.stat().st_size > 512:
        raise ValueError("oversized candidate checksum")
    line = checksum.read_text(encoding="ascii").strip().split()
    if line != [sha(load_file(source)), source.name]:
        raise ValueError("archive digest or checksum filename does not match")
    if args.sha256 and args.sha256 != line[0]:
        raise ValueError("archive does not match independently supplied digest")
    entries = unpack(source)
    manifest = json.loads(entries.pop(MANIFEST)[0])
    files = manifest["files"]
    if manifest["format"] != "writwell.candidate/v1" or set(files) != set(entries):
        raise ValueError("package manifest path set does not match")
    if args.commit and (manifest["git_commit"] != args.commit or manifest["working_tree"]):
        raise ValueError("package is not a clean build of the expected commit")
    allowed = {"writwell", "writwell.exe", "INSTALL.md", "BUILD.txt"}
    required = {"INSTALL.md", "BUILD.txt", "workstation/index.html", "notices/dependencies.json"}
    if not required.issubset(entries) or manifest["entrypoint"] not in {"writwell", "writwell.exe"}:
        raise ValueError("required candidate paths are missing")
    if entries.get(manifest["entrypoint"], (None, None))[1] != 0o755:
        raise ValueError("candidate entrypoint must be executable")
    for name in entries:
        if name not in allowed and not name.startswith(("workstation/", "examples/", "notices/")):
            raise ValueError("unexpected candidate content")
    for name, (data, mode) in entries.items():
        if files[name] != {"sha256": sha(data), "size": len(data), "mode": format(mode, "04o")}:
            raise ValueError(f"package manifest mismatch for {name}")
    if args.extract:
        parent = args.extract.resolve()
        parent.mkdir(parents=True, exist_ok=True)
        destination = Path(tempfile.mkdtemp(prefix="writwell-candidate-", dir=parent))
        entries[MANIFEST] = (json_bytes(manifest), 0o644)
        for name, (data, mode) in entries.items():
            file = destination.joinpath(*PurePosixPath(name).parts)
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(data)
            file.chmod(mode)
        print(destination)
    else:
        print(json.dumps({"sha256": line[0], "git_commit": manifest["git_commit"],
                          "identity": manifest["identity"], "files": len(files)}))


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
    except (ValueError, OSError, KeyError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"candidate check failed: {error}\n")


if __name__ == "__main__":
    main()
