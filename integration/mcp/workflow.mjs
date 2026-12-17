import assert from "node:assert/strict";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { cli, command, contract, operator, setup } from "./harness.mjs";

export const workflowId = "synthetic-flow";
export const vaultSelector = { server: "vault", tool: "read_note", action: "read", resource: "confidential.txt" };
export const exitSelector = { server: "fixture", tool: "write_file", action: "export", resource: "export.txt" };

export function workflowFixture(t) {
  const policy = contract.replace("permissions:\n", `permissions:\n  - ${JSON.stringify(vaultSelector)}\n`)
    .replace("max_dispatches: 1", "max_dispatches: 3");
  const fixture = setup(t, { contract: policy, captureReplay: true, catalogMs: 8_000, startupMs: 18_000 });
  const vault = join(fixture.root, "vault");
  mkdirSync(vault);
  writeFileSync(join(vault, "confidential.txt"), "synthetic confidential fixture");
  fixture.config.workflow = workflowId;
  fixture.config.upstreams.push({
    ...fixture.config.upstreams[0], id: "vault", working_directory: vault,
    args: [fileURLToPath(new URL("fixtures/workflow-vault.mjs", import.meta.url))],
  });
  fixture.config.bindings[0].flow.classification = "public";
  fixture.write();
  const inspected = cli(fixture, "inspect");
  assert.equal(inspected.status, 0, inspected.stderr);
  const pin = JSON.parse(inspected.stdout).tools.find((tool) => tool.server === "vault" && tool.tool === "read_note");
  assert.match(pin.fingerprint, /^[a-f0-9]{64}$/);
  fixture.config.bindings.push({
    name: "read_confidential", server: "vault", tool: "read_note", action: "read",
    resource_argument: "path", flow: { kind: "local", classification: "confidential" },
    fingerprint: pin.fingerprint,
  });
  fixture.write();
  const counts = () => {
    const file = join(vault, "vault-count.jsonl");
    return [existsSync(file) ? readFileSync(file, "utf8").trim().split("\n").length : 0, fixture.invocations().length];
  };
  return { fixture, policy, counts };
}

export function checked(fixture, args, code = 0) {
  const result = command(fixture, args);
  assert.equal(result.status, code, result.stdout + result.stderr);
  return JSON.parse(result.stdout);
}

export function lifecycle(fixture, action, revision, expected, id = workflowId) {
  const args = ["workflows", action, id, String(revision)];
  if (action === "terminate") args.push("--confirm-termination");
  const result = operator(fixture, args);
  assert.equal(result.status, expected ?? 0, result.stdout + result.stderr);
  return result.status === 0 ? JSON.parse(result.stdout) : undefined;
}

export function readConfidential(client) {
  return client.callTool({ name: "read_confidential", arguments: { path: "confidential.txt" } }, { timeout: 8_000 });
}
