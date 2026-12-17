import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, isAbsolute, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const required = [
  "AGENTS.md",
  "README.md",
  "ROADMAP.md",
  "SESSION.md",
  "TODO.md",
  "CHANGELOG.md",
  "CONTRIBUTING.md",
  "SECURITY.md",
  "docs/README.md",
  "docs/architecture/overview.md",
  "docs/architecture/decisions/0001-rust-workspace.md",
  "docs/architecture/decisions/0002-local-first-sqlite.md",
  "docs/architecture/decisions/0003-deterministic-authorization.md",
  "docs/architecture/decisions/0004-mcp-stdio.md",
  "docs/architecture/decisions/0005-shared-policy-semantics.md",
  "docs/architecture/decisions/0006-dark-first-workstation.md",
  "docs/architecture/decisions/0007-transactional-evidence.md",
  "docs/architecture/decisions/0008-workstation-owner-boundary.md",
  "docs/specifications/operator-api.md",
  "docs/specifications/operator-api.openapi.json",
  "docs/security/workstation.md",
  "docs/brand/workstation.md",
  "docs/workstation.md",
  "docs/engineering/handoffs/WW-M5-01.md",
  "docs/engineering/handoffs/WW-M6-01.md",
  "docs/engineering/handoffs/WW-PREVIEW-01.md",
  "docs/release/preview/candidates.md",
  "docs/release/preview/diagnostics.md",
  "docs/release/preview/triage.md",
  "docs/engineering/handoffs/WW-PREVIEW-02.md",
  "docs/engineering/handoffs/WW-PREVIEW-03.md",
  "docs/engineering/handoffs/WW-M7-01.md",
  "docs/engineering/handoffs/WW-M8-01.md",
  "docs/specifications/managed-configuration.md",
  "docs/specifications/workflow-security-model.md",
  "docs/specifications/workflow-lifecycle.md",
  "docs/specifications/workflow-information-flow.md",
  "docs/specifications/workflow-evidence.md",
  "docs/specifications/workflow-replay.md",
  "docs/specifications/workflow-verification.md",
  "docs/release/preview/evaluator-start.md",
  "docs/release/preview/evaluator-session.md",
  "docs/release/preview/expected-results.md",
  "docs/release/preview/support-playbook.md",
  "docs/release/preview/distribution-runbook.md",
  "docs/release/preview/launch-decision.md",
  "docs/release/preview/friction-register.md",
  "docs/release/preview/toolkit.md",
  "docs/engineering/m6-acceptance.md",
  "docs/security/claims.md",
  "docs/security/adversarial-evaluation.md",
  "docs/security/dependency-audit.md",
  "docs/compatibility/mcp-matrix.md",
  "docs/benchmarks/methodology.md",
  "docs/benchmarks/results.md",
  "docs/release/install.md",
  "docs/release/packaging.md",
  "docs/release/readiness.md",
  "docs/specifications/product.md",
  "docs/specifications/execution-contract.md",
  "docs/specifications/evidence.md",
  "docs/specifications/replay.md",
  "docs/specifications/cli.md",
  "docs/specifications/verification.md",
  "docs/specifications/mcp-integration.md",
  "docs/security/threat-model.md",
  "docs/brand/identity.md",
  "docs/engineering/handoffs/README.md",
  "docs/engineering/handoffs/WW-M0-01.md",
  "docs/engineering/handoffs/WW-M1-01.md",
  "docs/engineering/handoffs/WW-M2-01.md",
  "docs/engineering/handoffs/WW-M3-01.md",
  "docs/engineering/handoffs/WW-M4-01.md",
  "docs/specifications/durable-authorization.md",
  "docs/specifications/approval-authority.md",
  "docs/specifications/execution-recovery.md",
  "docs/specifications/gateway-configuration.md",
];

function markdownFiles(directory, recurse) {
  if (!existsSync(directory)) return [];

  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const path = resolve(directory, entry.name);
    if (entry.isDirectory() && recurse) return markdownFiles(path, true);
    return entry.isFile() && entry.name.endsWith(".md") ? [path] : [];
  });
}

function isInsideRepository(path) {
  const rel = relative(root, path);
  return !isAbsolute(rel) && rel !== ".." && !rel.startsWith(".." + sep);
}

function prose(path) {
  return readFileSync(path, "utf8").replace(
    /^[ \t]{0,3}([\x60~]{3,})[^\n]*\n[\s\S]*?^[ \t]{0,3}\1[ \t]*$/gm,
    "",
  );
}

function headings(path) {
  const seen = new Map();
  const anchors = new Set();
  for (const match of prose(path).matchAll(/^#{1,6}[ \t]+(.+)$/gm)) {
    const slug = match[1]
      .replace(/[ \t]+#+[ \t]*$/, "")
      .trim()
      .toLowerCase()
      .replace(/[^\p{L}\p{N}_ -]/gu, "")
      .replace(/ /g, "-");
    const count = seen.get(slug) ?? 0;
    const anchor = count === 0 ? slug : slug + "-" + count;
    anchors.add(anchor);
    seen.set(slug, count + 1);
  }
  return anchors;
}

const failures = required
  .filter((path) => !existsSync(resolve(root, path)))
  .map((path) => "Missing required document: " + path);
const files = [
  ...markdownFiles(root, false),
  ...markdownFiles(resolve(root, "docs"), true),
];
let localTargets = 0;

for (const file of files) {
  const source = prose(file);
  const links = [
    ...source.matchAll(/\[[^\]\n]*\]\(\s*(?:<([^>\n]+)>|([^\s)]*))(?=\s|\))/g),
    ...source.matchAll(/<img\b[^>]*\bsrc=(?:"([^"]+)"|'([^']+)')/gi),
  ];
  for (const match of links) {
    const target = match[1] ?? match[2];
    if (/^(?:[a-z][a-z\d+.-]*:|\/\/)/i.test(target)) continue;
    localTargets += 1;
    const label = relative(root, file) + " -> " + (target || "(empty)");
    if (!target || target === "#") {
      failures.push("Unresolved link: " + label);
      continue;
    }

    const [pathPart, fragment = ""] = target.split("#", 2);
    try {
      const resolved = pathPart
        ? resolve(dirname(file), decodeURIComponent(pathPart))
        : file;
      if (!isInsideRepository(resolved) || !existsSync(resolved)) {
        failures.push("Missing local target: " + label);
      } else if (
        fragment &&
        statSync(resolved).isFile() &&
        resolved.toLowerCase().endsWith(".md") &&
        !headings(resolved).has(decodeURIComponent(fragment))
      ) {
        failures.push("Missing Markdown heading: " + label);
      }
    } catch (error) {
      failures.push("Cannot check " + label + " (" + error.message + ")");
    }
  }
}

if (failures.length > 0) {
  for (const failure of failures) console.error(failure);
  process.exitCode = 1;
} else {
  console.log(
    "Checked " + required.length + " required documents, " + files.length +
      " Markdown files, and " + localTargets + " local links and image targets.",
  );
}
