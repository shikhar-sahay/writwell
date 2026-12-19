"""Collect allowlisted observations from explicitly selected synthetic preview reports."""

import json

import preview_report as reporting
import preview_state as state
from candidate_registry import read_json
from preview_package import Blocked


FORMAT = "writwell.preview-diagnostics/v1"
REPORT_FORMAT = "writwell.preview-report/v1"
FIXTURE = "writwell.synthetic-preview/v1"
SNAPSHOT = "preview-checkpoint.json"
LIMIT = 32 * 1024
OUTCOMES = {"running", "pass", "failed", "blocked", "interrupted"}
CLEANUP = {"pending", "removed", "retained", "blocked", "not_created", "not_requested"}
FAILURES = {"failed", "blocked", "unsupported", "interrupted"}
LIFECYCLE = {"busy", "idle", "not-inspected"}

PREREQUISITES = {"platform", "architecture", "python", "native_runtime", "loopback", "temporary_state", "browser"}
INSTALLATION = {"integrity", "binary", "configuration"}
AUTHORIZATION = {"allowed", "denied", "clearance", "substitution", "budget"}
DURABLE = {"restart", "recovery"}
EVIDENCE = {"evidence", "wrong_key", "changed_evidence", "checkpoint"}
REPLAY = {"baseline", "counterfactual"}
MODEL = {"restrictive", "counterexample", "inconclusive"}
AUTH_ERRORS = {"auth_bootstrap", "auth_session", "auth_logout", "auth_revocation"}


def select(value, allowed, fallback):
    return value if isinstance(value, str) and value in allowed else fallback


def source_report(raw):
    if not isinstance(raw, dict) or raw.get("format") != REPORT_FORMAT or raw.get("fixture") != FIXTURE:
        raise ValueError("unsupported synthetic preview report")
    rows = raw.get("checks")
    if not isinstance(rows, list) or len(rows) > 48:
        raise ValueError("invalid diagnostic check count")
    report = reporting.Report(select(raw.get("platform"), {"windows", "linux"}, "other"),
                              select(raw.get("architecture"), {"x86_64"}, "other"))
    candidate = raw.get("package")
    if isinstance(candidate, dict):
        try:
            report.package(candidate)
        except (KeyError, TypeError, AttributeError, Blocked):
            pass
    for row in rows:
        if not isinstance(row, dict):
            continue
        name = select(row.get("name"), reporting.CHECKS, None)
        status = select(row.get("status"), reporting.STATUSES, None)
        if name and status:
            observed = row.get("observed")
            category = select(row.get("category"), reporting.CATEGORIES, "invalid_output" if row.get("category") else None)
            reporting_observations = {key: value for key, value in observed.items()
                                      if key in reporting.COUNTS | reporting.FLAGS | reporting.ENUMS.keys()} \
                if isinstance(observed, dict) else {}
            report.check(name, status, category, **reporting_observations)
    report.data["state"] = select(raw.get("state"), OUTCOMES, "running")
    report.data["cleanup"] = select(raw.get("cleanup"), CLEANUP, "pending")
    active = select(raw.get("active_step"), reporting.CHECKS, None)
    if report.data["state"] == "running" and active:
        report.data["active_step"] = active
    return report.data


def classify(row):
    step, error = row["name"], row.get("category", "invalid_output")
    if step == "cleanup":
        return "cleanup-failure"
    if error in {"deadline", "interrupt", "local_io", "invalid_output"}:
        return "unknown-failure"
    if step in PREREQUISITES:
        return "environment-prerequisite"
    if step in INSTALLATION:
        return "installation-failure"
    if error in AUTH_ERRORS:
        return "authentication-failure"
    if error == "mcp_protocol":
        return "mcp-protocol-mismatch"
    if error == "upstream_result":
        return "upstream-failure"
    if step in AUTHORIZATION:
        return "authorization-expectation"
    if step in DURABLE:
        return "durable-state-failure"
    if step in EVIDENCE:
        return "evidence-verification"
    if step in REPLAY:
        return "replay-mismatch"
    if step in MODEL:
        return "bounded-verification-limitation"
    return "unknown-failure"


def failures(report):
    return [{"step": row["name"], "error": row.get("category", "invalid_output"), "class": classify(row)}
            for row in report["checks"] if row["status"] in FAILURES]


RUNTIME_FORMAT = "writwell.runtime-observations/v1"
RUNTIME_CATEGORIES = set("""
    starting authority_opened listener_bound ready draining stopped shutdown_failure
    invalid_configuration ownership_conflict state_permissions storage_failure signing_failure
    authentication_required authorization_denied approval_required approval_reviewed revocation_committed
    configuration_validated configuration_selected budget_exhausted resource_limit schema_mismatch
    executable_identity_mismatch upstream_startup_failure endpoint_admission_failure tls_trust_failure
    upstream_authentication_failure upstream_connection_failure protocol_incompatibility request_timeout
    response_validation_failure reservation_committed dispatch_attempted outcome_recorded
    ambiguous_outcome recovered_unknown evidence_failure unclassified
""".split())


def runtime_summary(raw):
    if not isinstance(raw, dict):
        raise ValueError("invalid runtime status")
    status = raw.get("operations")
    if not isinstance(status, dict) or status.get("format") != RUNTIME_FORMAT:
        raise ValueError("unsupported runtime observations")
    report = status.get("observations")
    if not isinstance(report, dict):
        raise ValueError("invalid runtime observations")

    def count(value):
        return value if type(value) is int and 0 <= value < 2**32 else None

    observed = report.get("counters", {})
    events = report.get("recent", [])
    if not isinstance(observed, dict) or len(observed) > 64 or not isinstance(events, list) or len(events) > 32:
        raise ValueError("invalid runtime observation bounds")
    result = {
        "format": RUNTIME_FORMAT,
        "source": "process_local",
        "readiness": select(status.get("readiness"), {"ready", "not_ready", "upstream_degraded", "unavailable"}, "unclassified"),
        "uptime_seconds": count(status.get("uptime_seconds")),
        "counters": {key: observed[key] for key in sorted(RUNTIME_CATEGORIES & observed.keys()) if count(observed[key]) is not None},
        "recent": [],
    }
    for event in events:
        if not isinstance(event, dict):
            continue
        category = select(event.get("category"), RUNTIME_CATEGORIES, None)
        uptime = count(event.get("uptime_seconds"))
        if category is not None and uptime is not None:
            result["recent"].append({"category": category, "uptime_seconds": uptime})
    deployment = raw.get("deployment")
    if isinstance(deployment, dict):
        result["ingress"] = select(deployment.get("ingress"), {"stdio", "stdio_and_http", "http_only"}, "unclassified")
        for field in ("configured_http_upstreams", "configured_stdio_upstreams"):
            if count(deployment.get(field)) is not None:
                result[field] = deployment[field]
    return result


def collect(raw, lifecycle="not-inspected", previous=None, runtime=None):
    report = source_report(raw)
    earlier = source_report(previous) if previous is not None else None
    observed = failures(report)
    reproducibility = "not-tested"
    if earlier is not None:
        same_context = all(earlier.get(key) == report.get(key) for key in ("platform", "architecture", "package"))
        if report == earlier:
            reproducibility = "same-observations-independence-unestablished"
        elif same_context and observed and any(row in failures(earlier) for row in observed):
            reproducibility = "matching-failure-in-selected-report"
        else:
            reproducibility = "selected-report-did-not-match"
    result = {"format": FORMAT, "report": report, "process_status": lifecycle,
              "failures": observed, "reproducibility": reproducibility}
    if runtime is not None:
        result["runtime"] = runtime_summary(runtime)
    return result


def load(args):
    if args.run is None:
        return read_json(args.report, LIMIT), "not-inspected"
    root = state.locate(args.run)
    try:
        with state.locked(root):
            return read_json(root / SNAPSHOT, LIMIT), "idle"
    except Blocked as error:
        if error.args != ("workspace_busy",):
            raise
        raise ValueError("synthetic run is busy; select a completed export or wait") from error
    except FileNotFoundError as error:
        raise ValueError("no committed checkpoint in this synthetic workspace") from error


def parse_diagnostic(raw):
    if not isinstance(raw, dict) or raw.get("format") != FORMAT:
        raise ValueError("unsupported preview diagnostic")
    result = collect(raw.get("report"), select(raw.get("process_status"), LIFECYCLE, "not-inspected"))
    result["reproducibility"] = select(raw.get("reproducibility"), {
        "not-tested", "same-observations-independence-unestablished",
        "matching-failure-in-selected-report", "selected-report-did-not-match",
    }, "not-tested")
    return result


def render(diagnostic):
    report = diagnostic["report"]
    rows = ["# Synthetic preview diagnostics", "", f"Outcome **{report['state']}**. Cleanup **{report['cleanup']}**.",
            f"Runner lock **{diagnostic['process_status']}**. Reproduction **{diagnostic['reproducibility']}**.",
            f"Platform {report['platform']} / {report['architecture']}.", ""]
    if "package" in report:
        rows.extend([f"Candidate {report['package']['identity']}.", ""])
    if report.get("active_step"):
        rows.extend([f"Last recorded running step **{report['active_step']}**.", ""])
    if "runtime" in diagnostic:
        runtime = diagnostic["runtime"]
        rows.extend(["## Local gateway observations", "",
                     f"Readiness **{runtime['readiness']}**. Ingress **{runtime.get('ingress', 'unclassified')}**.",
                     "Counters cover the selected gateway process lifetime.", "",
                     "| Category | Observed count |", "| --- | --- |"])
        rows.extend(f"| {category} | {count} |" for category, count in runtime["counters"].items())
        rows.append("")
    rows.extend(["| Failed step | Observed error | Classification |",
                 "| --- | --- | --- |"])
    for failure in diagnostic["failures"]:
        rows.append(f"| {failure['step']} | {failure['error']} | {failure['class']} |")
    if not diagnostic["failures"]:
        rows.append("| None recorded | No failure details | Unknown if the run was interrupted |")
    rows.extend(["", "Use a fresh synthetic workspace to reproduce. For a timeout, check the recorded phase "
                 "and prerequisites before assigning a cause. Use offline resume only for retained evidence.",
                 "", "Credentials, evidence, database files and process output can remain sensitive in the local workspace. "
                 "Review this summary before sharing it through an authorized channel.", "",
                 "| Check | Status | Observations |", "| --- | --- | --- |"])
    for row in report["checks"]:
        observed = ", ".join(f"{key} {value}" for key, value in row.get("observed", {}).items())
        rows.append(f"| {row['name']} | {row['status']} | {observed} |")
    return "\n".join([*rows, ""])


def write(diagnostic, directory):
    payloads = {"diagnostics.json": json.dumps(diagnostic, indent=2, sort_keys=True) + "\n",
                "diagnostics.md": render(diagnostic)}
    if any(len(value.encode()) > LIMIT for value in payloads.values()):
        raise ValueError("diagnostic output limit")
    if directory is not None:
        directory.mkdir(mode=0o700, exist_ok=False)
        for filename, value in payloads.items():
            with (directory / filename).open("x", encoding="utf-8") as stream:
                stream.write(value)
    return payloads["diagnostics.json"] if directory is None else payloads["diagnostics.md"]
