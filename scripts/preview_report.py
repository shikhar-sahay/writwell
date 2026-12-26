"""Allowlisted preview output. Raw diagnostics never enter this module."""

import json
from pathlib import Path
from tempfile import NamedTemporaryFile
from subprocess import TimeoutExpired

from preview_package import Blocked, COMMIT, HEX, VERSION, require


STATUSES = {"pass", "warning", "blocked", "unsupported", "failed", "interrupted"}
CHECKS = {
    "platform", "architecture", "python", "integrity", "native_runtime", "binary", "loopback",
    "temporary_state", "browser", "analysis", "configuration", "gateway_discovery", "workstation_ready",
    "workstation_auth",
    "allowed", "denied", "clearance", "approval", "substitution", "restart", "budget", "recovery",
    "evidence", "wrong_key", "changed_evidence", "checkpoint", "baseline", "counterfactual",
    "restrictive", "counterexample", "inconclusive", "offline_isolation", "cleanup", "workspace",
}
COUNTS = {
    "files", "before", "after", "receipts", "decisions", "divergence", "states", "transitions",
    "depth", "upstream", "budget_used", "unknown", "step_count", "response_code", "gateway_ms", "workstation_ms",
}
ENUMS = {
    "coverage": {"valid_checkpoint_anchored", "valid_prefix_incomplete_checkpoint"},
    "result": {"invalid", "matched", "counterexample_found", "inconclusive_resource_limit",
               "exhaustive_for_declared_finite_model", "no_counterexample_within_bounds", "recovered_unknown"},
}
FLAGS = {"preserved_facts", "hypothetical", "reproduced", "distinct_key", "distinct_credential",
         "explicit_deny", "insufficient_clearance", "budget_exhausted"}
CATEGORIES = {
    "platform", "architecture", "python", "manifest_limit", "manifest_duplicate", "unsafe_file",
    "expected_digest", "archive_limit", "archive_digest", "archive_manifest", "archive_format",
    "unsafe_manifest_path", "expected_commit", "extracted_manifest", "candidate_identity",
    "required_files", "unexpected_package_file", "file_size", "file_mode", "file_digest", "glibc", "native_runtime",
    "temporary_state", "temporary_permissions", "binary_start", "browser_missing", "browser_optional",
    "local_io", "process_exit", "deadline", "invalid_output", "unexpected_outcome",
    "unsafe_workspace", "workspace_permissions", "replaced_workspace", "workspace_marker",
    "workspace_lock", "workspace_busy", "workspace_limit", "unsafe_workspace_entry",
    "interrupt", "configuration", "doctor_required", "loopback", "approval_required",
    "auth_bootstrap", "auth_session", "auth_logout", "auth_revocation", "mcp_protocol", "upstream_result",
}
HINTS = {
    "platform": "Use a supported Windows or Ubuntu 24.04 package.",
    "architecture": "Use the x86-64 package on a compatible host.",
    "python": "Run this script with Python 3.13 or later.",
    "integrity": "Check the expected commit and trusted archive digest, then extract a fresh copy.",
    "native_runtime": "Check the x64 Visual C++ v14 runtime or Ubuntu 24.04 glibc and libgcc.",
    "binary": "Verify that the extracted CLI starts and that local execution is allowed.",
    "loopback": "Permit a local IPv4 loopback listener with an ephemeral port.",
    "temporary_state": "Use a writable, private operating-system temporary directory.",
    "browser": "Use a trusted local browser for the interactive tour.",
    "configuration": "Check the package and use a fresh synthetic run directory.",
    "workstation_ready": "Check that local script execution and IPv4 loopback are available.",
    "workspace": "Stop the local preview processes and inspect the tracked workspace.",
    "cleanup": "Leave the blocked workspace in place for local inspection.",
}


def failure(error):
    if isinstance(error, KeyboardInterrupt):
        return "interrupt"
    if isinstance(error, (TimeoutError, TimeoutExpired)):
        return "deadline"
    if isinstance(error, OSError):
        return "local_io"
    if isinstance(error, Blocked) and error.args and isinstance(error.args[0], str) and error.args[0] in CATEGORIES:
        return error.args[0]
    return "invalid_output"


class Report:
    def __init__(self, system, architecture):
        self.snapshot = None
        self.data = {
            "format": "writwell.preview-report/v1",
            "fixture": "writwell.synthetic-preview/v1",
            "platform": system if system in {"windows", "linux"} else "other",
            "architecture": "x86_64" if architecture == "x86_64" else "other",
            "state": "running",
            "cleanup": "pending",
            "checks": [],
            "limitations": [
                "Synthetic data and local subprocesses only.",
                "Archive digests require an independently trusted source.",
                "Direct host actions and independently verified build provenance are outside this report.",
            ],
        }

    def package(self, data):
        commit, checksum, name = (data[key] for key in ("commit", "archive_sha256", "identity"))
        require(bool(COMMIT.fullmatch(commit) and HEX.fullmatch(checksum)), "candidate_identity")
        prefix = "writwell-"
        suffix = f"-{commit[:12]}-{self.data['platform']}-x86_64"
        require(name.startswith(prefix) and name.endswith(suffix)
                and bool(VERSION.fullmatch(name[len(prefix):-len(suffix)])), "candidate_identity")
        self.data["package"] = {"identity": name, "commit": commit, "archive_sha256": checksum}

    def signing_key(self, public_key):
        require(isinstance(public_key, str) and bool(HEX.fullmatch(public_key)), "invalid_output")
        from hashlib import sha256
        self.data["signer_fingerprint"] = sha256(bytes.fromhex(public_key)).hexdigest()

    def check(self, name, status="pass", category=None, **observed):
        require(name in CHECKS and status in STATUSES and len(self.data["checks"]) < 48, "invalid_output")
        row = {"name": name, "status": status}
        if category:
            row["category"] = category if category in CATEGORIES else "invalid_output"
            if name in HINTS:
                row["action"] = HINTS[name]
        safe = {key: value for key, value in observed.items()
                if (key in COUNTS and type(value) is int and -1000000 <= value <= 1000000)
                or (key in FLAGS and type(value) is bool)
                or (key in ENUMS and isinstance(value, str) and value in ENUMS[key])}
        if safe:
            row["observed"] = safe
        self.data["checks"].append(row)
        if self.snapshot is not None:
            self.write_snapshot(self.snapshot)

    def write_snapshot(self, path):
        data = {key: value for key, value in self.data.items() if key != "signer_fingerprint"}
        encoded = (json.dumps(data, sort_keys=True) + "\n").encode()
        require(len(encoded) <= 32 * 1024, "invalid_output")
        with NamedTemporaryFile(dir=path.parent, prefix=".checkpoint-", delete=False) as stream:
            temporary = Path(stream.name)
            try:
                stream.write(encoded)
                stream.close()
                temporary.replace(path)
            finally:
                stream.close()
                temporary.unlink(missing_ok=True)

    def finish(self, state, cleanup):
        require(state in {"pass", "failed", "blocked", "interrupted"}
                and cleanup in {"removed", "retained", "blocked", "not_created", "not_requested"},
                "invalid_output")
        self.data["state"], self.data["cleanup"] = state, cleanup
        self.data.pop("active_step", None)

    def json(self):
        return json.dumps(self.data, indent=2, sort_keys=True) + "\n"

    def markdown(self):
        data = self.data
        rows = ["# Writwell synthetic preview", "", f"Result **{data['state']}**. Cleanup **{data['cleanup']}**.",
                "", f"Platform {data['platform']} / {data['architecture']}.", ""]
        if "package" in data:
            rows.extend([f"Candidate {data['package']['identity']}.", ""])
        rows.extend(["| Check | Result | Observation |", "| --- | --- | --- |"])
        for check in data["checks"]:
            observed = ", ".join(f"{key} {value}" for key, value in check.get("observed", {}).items())
            detail = observed or check.get("category", "")
            rows.append(f"| {check['name']} | {check['status']} | {detail} |")
        rows.extend(["", *[f"- {line}" for line in data["limitations"]], ""])
        return "\n".join(rows)

    def write(self, directory):
        for filename, content in (("report.json", self.json()), ("report.md", self.markdown())):
            require(len(content.encode()) <= 32 * 1024, "invalid_output")
            pending = Path(directory, "." + filename + ".pending")
            with pending.open("x", encoding="utf-8") as stream:
                stream.write(content)
            pending.replace(Path(directory, filename))
