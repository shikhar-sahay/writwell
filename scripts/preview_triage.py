"""Prepare a local issue draft from explicitly selected synthetic diagnostics."""

import hashlib
import json

import preview_diagnostics as diagnostics


CATEGORIES = {"security", "correctness", "interoperability", "packaging", "installation", "reliability",
              "performance", "documentation", "usability", "needs-investigation"}
IMPACT = {"unknown", "blocked-evaluation", "degraded-evaluation", "minor-friction"}
SEVERITY = {"unassessed", "low", "moderate", "high"}
SUGGESTIONS = {"cleanup-failure": "reliability", "environment-prerequisite": "installation",
               "installation-failure": "packaging", "mcp-protocol-mismatch": "interoperability",
               "upstream-failure": "interoperability", "durable-state-failure": "reliability",
               "evidence-verification": "correctness", "replay-mismatch": "correctness"}
EXPECTED = {
    "environment-prerequisite": "A supported host satisfies the documented runtime prerequisites.",
    "installation-failure": "The archive passes its expected identity and installation checks.",
    "authentication-failure": "The local workstation accepts the one-use code and enforces session revocation.",
    "authorization-expectation": "The synthetic operation follows its exact policy, approval and budget.",
    "mcp-protocol-mismatch": "The fixture uses the supported MCP protocol with correlated responses.",
    "upstream-failure": "The fixture returns the expected result for the permitted synthetic request.",
    "durable-state-failure": "The durable session survives restart and preserves uncertainty without redispatch.",
    "evidence-verification": "Offline verification reports the expected trust and coverage for the fixture evidence.",
    "replay-mismatch": "Replay reports the fixture baseline and labeled counterfactual divergence.",
    "bounded-verification-limitation": "The checker returns the expected bounded result or an explicit resource limit.",
    "cleanup-failure": "The disposable workspace is cleaned up or deliberately kept under its recorded policy.",
    "unknown-failure": "The synthetic run records a result for the selected phase.",
}


def draft(raw, category=None, impact="unknown", severity="unassessed"):
    diagnostic = diagnostics.parse_diagnostic(raw)
    report = diagnostic["report"]
    failures = diagnostic["failures"]
    if failures:
        issue = failures[0]
    elif report["state"] != "pass":
        issue = {"step": report.get("active_step", "workspace"), "error": "no-terminal-result", "class": "unknown-failure"}
    else:
        raise ValueError("no failure recorded in the selected diagnostic")

    issue_class = issue["class"]
    if category is None:
        category = SUGGESTIONS.get(issue_class, "needs-investigation")
    if category not in CATEGORIES or impact not in IMPACT or severity not in SEVERITY:
        raise ValueError("unsupported triage classification")
    signature = ["writwell.preview-duplicate/v1", report["platform"], report["architecture"],
                 issue["step"], issue["error"], issue_class]
    fingerprint = hashlib.sha256(json.dumps(signature, separators=(",", ":")).encode()).hexdigest()[:24]
    package = report.get("package", {})
    rows = [
        f"# Synthetic preview issue in {issue['step']}", "",
        f"- Candidate **{package.get('identity', 'unknown')}**",
        f"- Platform **{report['platform']} / {report['architecture']}**",
        f"- Category **{category}**",
        f"- Suggested severity **{severity}**",
        f"- Evaluator impact **{impact}**",
        f"- Duplicate fingerprint `{fingerprint}`",
        "", "## Expected", "", EXPECTED[issue_class],
        "", "## Actual", "",
        f"The {issue['step']} phase recorded **{issue['error']}** with outcome **{report['state']}**.",
        f"Cleanup **{report['cleanup']}**. Reproduction **{diagnostic['reproducibility']}**.",
        "", "## Reproduction", "",
        "1. Use the exact candidate and platform above with an independently verified archive.",
        "2. Start a fresh synthetic preview run and repeat the recorded phase.",
        "3. Compare the sanitized observations below. For uncertain executions, use offline diagnosis and avoid redispatch.",
        "", "## Sanitized observations", "",
        "| Check | Status | Observed values |", "| --- | --- | --- |",
    ]
    for row in report["checks"]:
        values = ", ".join(f"{key} {value}" for key, value in row.get("observed", {}).items())
        rows.append(f"| {row['name']} | {row['status']} | {values} |")
    rows.extend(["", "## Review before sharing", "",
                 "The duplicate fingerprint groups symptoms. Different causes can share a signature, and truncated "
                 "hashes can collide. A single diagnostic can warrant investigation without confirming a vulnerability.",
                 "Keep credentials, raw logs and evidence in the local workspace until their handling is authorized.", ""])
    text = "\n".join(rows)
    if len(text.encode()) > diagnostics.LIMIT:
        raise ValueError("issue draft size limit")
    return text


def write(args):
    raw = diagnostics.read_json(args.diagnostic, diagnostics.LIMIT)
    text = draft(raw, args.category, args.impact, args.severity)
    with args.output.open("x", encoding="utf-8") as stream:
        stream.write(text)
    return text
