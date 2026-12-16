"""Read-only release identity registry and offline candidate commands."""

import argparse
import json
import re
from datetime import datetime, timezone
from pathlib import Path

from preview_package import Blocked, COMMIT, HEX, VERSION, regular


SCHEMA = "writwell.candidate-registry/v1"
REPOSITORY = "shikhar-sahay/writwell"
WORKFLOW = ".github/workflows/ci.yml"
CONTENTS = "writwell.candidate/v1"
PROTOCOL = "2026-07-28"
PLATFORMS = {
    "windows": ("x86_64-pc-windows-msvc", ".zip", "writwell.exe", "msvc-v14-x64"),
    "ubuntu-24.04": ("x86_64-unknown-linux-gnu", ".tar.gz", "writwell", "glibc-2.39"),
}
STATES = {"frozen-reviewed", "engineering-only", "superseded", "rejected"}
REASONS = {"security-correction", "packaging-correction", "documentation-update",
           "dependency-remediation", "preview-workflow-improvement", "failed-acceptance"}
VERIFICATION = {"verified", "archive-verified", "rejected", "unverified"}
IDENTIFIER = re.compile(r"[a-z0-9][a-z0-9-]{2,95}")
UTC = re.compile(r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z")
MAX_JSON = 512 * 1024
DEFAULT = Path(__file__).resolve().parent.parent / "docs/release/preview/candidates.json"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def matches(pattern, value):
    return isinstance(value, str) and pattern.fullmatch(value) is not None


def fields(value, expected):
    require(isinstance(value, dict) and value.keys() == set(expected), "unexpected schema fields")


def one_of(value, options):
    return isinstance(value, str) and value in options


def strict_json(data, limit=MAX_JSON):
    require(len(data) <= limit, "JSON size limit")
    depth = 0
    quoted = escaped = False
    for byte in data:
        if escaped:
            escaped = False
        elif quoted:
            if byte == 92:
                escaped = True
            elif byte == 34:
                quoted = False
        elif byte == 34:
            quoted = True
        elif byte in (91, 123):
            depth += 1
            require(depth <= 32, "JSON nesting limit")
        elif byte in (93, 125):
            depth -= 1
            require(depth >= 0, "invalid JSON structure")

    def unique(pairs):
        result = dict(pairs)
        require(len(result) == len(pairs), "duplicate JSON key")
        return result

    def reject(_):
        raise ValueError("unsupported JSON numeric value")

    try:
        return json.loads(data.decode("utf-8"), object_pairs_hook=unique, parse_constant=reject, parse_float=reject)
    except (RecursionError, UnicodeError) as error:
        raise ValueError("invalid or excessively nested JSON") from error


def read_json(path, limit=MAX_JSON):
    require(regular(path).st_size <= limit, "JSON size limit")
    with path.open("rb") as stream:
        return strict_json(stream.read(limit + 1), limit)


def timestamp(value):
    require(matches(UTC, value), "invalid UTC timestamp")
    datetime.fromisoformat(value)


def build_identity(version, commit, platform):
    label = "windows" if platform == "windows" else "linux"
    return f"writwell-{version}-{commit[:12]}-{label}-x86_64"


def validate(data):
    fields(data, ("format", "candidates"))
    require(data["format"] == SCHEMA, "unsupported registry format")
    rows = data["candidates"]
    require(isinstance(rows, list) and 0 < len(rows) <= 128, "invalid candidate count")
    seen, digests = {}, set()
    for row in rows:
        fields(row, ("id", "source_commit", "build_identity", "platform", "architecture", "archive",
                     "archive_sha256", "manifest_sha256", "ci", "verification", "contents_version",
                     "native_prerequisite", "protocol", "supersedes", "engineering_status"))
        name, commit, system = row["id"], row["source_commit"], row["platform"]
        require(matches(IDENTIFIER, name) and name not in seen, "invalid or duplicate candidate identifier")
        require(matches(COMMIT, commit) and one_of(system, PLATFORMS), "invalid commit or platform")
        identity = row["build_identity"]
        require(isinstance(identity, str) and len(identity) <= 100, "invalid build identity")
        suffix = build_identity("", commit, system)[len("writwell-"):]
        version = identity[len("writwell-"):-len(suffix)]
        require(matches(VERSION, version) and build_identity(version, commit, system) == identity,
                "invalid build identity")
        _, extension, _, prerequisite = PLATFORMS[system]
        require(row["archive"] == identity + extension and row["architecture"] == "x86_64"
                and row["native_prerequisite"] == prerequisite, "invalid archive or prerequisite")
        require(row["contents_version"] == CONTENTS and row["protocol"] == PROTOCOL, "unsupported package version")
        require(matches(HEX, row["archive_sha256"]) and row["archive_sha256"] not in digests
                and matches(HEX, row["manifest_sha256"]), "invalid or duplicate archive digest")
        require(one_of(row["engineering_status"], STATES), "invalid engineering status")
        verification = row["verification"]
        fields(verification, ("status", "checked_at"))
        require(one_of(verification["status"], VERIFICATION), "invalid verification status")
        if verification["status"] == "unverified":
            require(verification["checked_at"] is None, "unexpected verification timestamp")
        else:
            timestamp(verification["checked_at"])
        ci = row["ci"]
        if ci is not None:
            fields(ci, ("repository", "workflow", "run_id", "attempt"))
            require(ci["repository"] == REPOSITORY and ci["workflow"] == WORKFLOW
                    and all(type(ci[key]) is int and 0 < ci[key] < 10**16 for key in ("run_id", "attempt")),
                    "invalid CI identity")
        prior = row["supersedes"]
        if prior is not None:
            fields(prior, ("id", "reason"))
            require(matches(IDENTIFIER, prior["id"]) and prior["id"] in seen
                    and seen[prior["id"]]["platform"] == system and one_of(prior["reason"], REASONS),
                    "invalid supersession reference")
        seen[name] = row
        digests.add(row["archive_sha256"])
    return seen


def registry(path):
    return validate(read_json(path))


def trust(row):
    return {
        "ci_provenance": "recorded-only" if row and row["ci"] else "unavailable",
        "signed_build_attestation": "unavailable",
        "independent_rebuild": "unestablished",
        "owner_distribution_approval": "not-authorized",
    }


def describe(row):
    return {**row, **trust(row)}


def trusted_archive(path, row):
    from candidate_archive import inspect_archive
    package = inspect_archive(path, row["archive_sha256"], row["source_commit"])
    require(path.name == row["archive"] and package.manifest_digest == row["manifest_sha256"]
            and package.manifest["identity"] == row["build_identity"]
            and package.platform == row["platform"], "registry metadata does not match archive")
    return package


def record(args, rows):
    from candidate_archive import inspect_archive
    package = inspect_archive(args.archive, args.sha256, args.commit)
    manifest = package.manifest
    require(args.archive.name == package.filename, "archive filename does not match build identity")
    require(args.id not in rows, "duplicate candidate identifier")
    prior = None if args.supersedes is None else {"id": args.supersedes, "reason": args.reason}
    require((prior is None) == (args.reason is None), "supersession requires both candidate and reason")
    ci = None if args.ci_run is None else {"repository": REPOSITORY, "workflow": WORKFLOW,
                                        "run_id": args.ci_run, "attempt": args.ci_attempt}
    row = {"id": args.id, "source_commit": args.commit, "build_identity": manifest["identity"],
           "platform": package.platform, "architecture": "x86_64", "archive": args.archive.name,
           "archive_sha256": args.sha256, "manifest_sha256": package.manifest_digest, "ci": ci,
           "verification": {"status": "archive-verified",
                            "checked_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")},
           "contents_version": CONTENTS, "native_prerequisite": PLATFORMS[package.platform][3],
           "protocol": PROTOCOL, "supersedes": prior, "engineering_status": "engineering-only"}
    data = {"format": SCHEMA, "candidates": [*rows.values(), row]}
    validate(data)
    with args.output.open("x", encoding="utf-8") as stream:
        json.dump(data, stream, indent=2, sort_keys=True)
        stream.write("\n")
    return describe(row)


def parser():
    cli = argparse.ArgumentParser(description=__doc__)
    bundled = Path(__file__).with_name("candidates.json")
    cli.add_argument("--registry", type=Path, default=bundled if bundled.is_file() else DEFAULT)
    cli.add_argument("--json", action="store_true")
    commands = cli.add_subparsers(dest="command", required=True)
    commands.add_parser("list")
    commands.add_parser("inspect").add_argument("id")
    verify = commands.add_parser("verify")
    verify.add_argument("id")
    verify.add_argument("archive", type=Path)
    verify.add_argument("--commit", help="independently supplied expected source commit")
    compare = commands.add_parser("compare")
    for side in ("left", "right"):
        compare.add_argument(side, type=Path)
        compare.add_argument(f"--{side}-sha256", required=True)
    create = commands.add_parser("record")
    create.add_argument("id")
    create.add_argument("archive", type=Path)
    create.add_argument("--sha256", required=True)
    create.add_argument("--commit", required=True)
    create.add_argument("--output", required=True, type=Path)
    create.add_argument("--ci-run", type=int)
    create.add_argument("--ci-attempt", type=int, default=1)
    create.add_argument("--supersedes")
    create.add_argument("--reason", choices=sorted(REASONS))
    return cli


def dispatch(args):
    if args.command == "compare":
        from candidate_archive import compare, inspect_archive
        return compare(inspect_archive(args.left, args.left_sha256),
                       inspect_archive(args.right, args.right_sha256))
    rows = registry(args.registry)
    if args.command == "list":
        return [describe(row) for row in rows.values()]
    if args.command == "record":
        return record(args, rows)
    require(args.id in rows, "unknown candidate")
    row = rows[args.id]
    if args.command == "inspect":
        return describe(row)
    require(args.commit is None or args.commit == row["source_commit"], "expected source commit does not match registry")
    package = trusted_archive(args.archive, row)
    return {"candidate": row["id"], **package.results(), **trust(row)}


def render(result, as_json=False):
    if as_json:
        return json.dumps(result, indent=2, sort_keys=True)
    if isinstance(result, list):
        return "\n".join(f"{row['id']}  {row['engineering_status']}  {row['ci_provenance']}  "
                         f"{row['owner_distribution_approval']}" for row in result)
    return "\n".join(f"{key.replace('_', ' ')}: "
                     f"{json.dumps(value, sort_keys=True) if isinstance(value, (dict, list)) else value}"
                     for key, value in result.items())


def main():
    cli = parser()
    args = cli.parse_args()
    try:
        print(render(dispatch(args), args.json))
    except (Blocked, OSError, ValueError) as error:
        # OS exceptions can include paths. Schema and archive errors use fixed messages.
        message = "candidate input or output unavailable" if isinstance(error, (Blocked, OSError)) else str(error)
        if args.json:
            print(json.dumps({"error": message}))
            return 1
        cli.exit(1, f"candidate operation failed: {message}\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
