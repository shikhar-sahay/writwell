import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { connect, operator, raw, request, tool } from "./harness.mjs";
import { checked, exitSelector, lifecycle, readConfidential, vaultSelector, workflowFixture } from "./workflow.mjs";

const denied = (code) => (error) => error.code === code;
const sorted = (value) => Array.isArray(value) ? value.map(sorted) :
  value && typeof value === "object" ? Object.fromEntries(Object.keys(value).sort().map((key) => [key, sorted(value[key])])) : value;
const hash = (domain, value) => createHash("sha256").update(domain).update(Buffer.from([0])).update(JSON.stringify(sorted(value))).digest("hex");

test("durable workflow controls real cross-tool effects and offline analysis", { timeout: 100_000 }, async (t) => {
  const { fixture, policy, counts } = workflowFixture(t);
  let { client } = await connect(t, fixture);
  await assert.rejects(readConfidential(client), denied(-32032));
  lifecycle(fixture, "activate", 0, 1);
  lifecycle(fixture, "create", 0, 1, "unrelated");
  assert.equal(lifecycle(fixture, "create", 0).status, "created");
  lifecycle(fixture, "activate", 0, 1);
  assert.equal(lifecycle(fixture, "activate", 1).status, "active");
  assert.deepEqual(counts(), [0, 0]);

  const exported = await tool(client, "export_note", "export.txt", "permitted before confidential read");
  assert.equal(exported.structuredContent.written, "export.txt");
  assert.deepEqual(counts(), [0, 1]);
  const read = await readConfidential(client);
  assert.equal(read.structuredContent.note, "synthetic confidential fixture");
  assert.deepEqual(counts(), [1, 1]);
  const attemptTransfer = (text) => tool(client, "export_note", "export.txt", text);
  await assert.rejects(attemptTransfer("prohibited transfer"), denied(-32030));
  assert.deepEqual(counts(), [1, 1]);
  assert.equal(fixture.output("export.txt"), "permitted before confidential read");
  await client.close();
  ({ client } = await connect(t, fixture));
  const restarted = JSON.parse(operator(fixture, ["workflows", "inspect"]).stdout);
  assert.equal(restarted.confidentiality, "confidential");
  assert.equal(restarted.consumed, 2);
  await assert.rejects(attemptTransfer("prohibited after restart"), denied(-32030));
  assert.deepEqual(counts(), [1, 1]);

  let challenge;
  await assert.rejects(tool(client, "write_note", "approval.txt", "pre-pause request"), (error) => {
    challenge = error.data?.challenge;
    return error.code === -32031 && Boolean(challenge);
  });
  const grant = () => operator(fixture, ["approvals", "approve", challenge], { input: `APPROVE ${challenge}\n` });
  assert.equal(grant().status, 0);
  assert.deepEqual(counts(), [1, 1]);
  assert.equal(lifecycle(fixture, "pause", 2).status, "paused");
  await assert.rejects(tool(client, "write_note", "approval.txt", "pre-pause request"), denied(-32032));
  assert.equal(lifecycle(fixture, "resume", 3).status, "active");
  await assert.rejects(tool(client, "write_note", "approval.txt", "pre-pause request"), denied(-32030));
  await assert.rejects(tool(client, "write_note", "approval.txt", "authoritative exact request"), (error) => {
    challenge = error.data?.challenge;
    return error.code === -32031 && Boolean(challenge);
  });
  assert.equal(grant().status, 0);
  assert.deepEqual(counts(), [1, 1]);
  await client.close();
  ({ client } = await connect(t, fixture));
  await assert.rejects(tool(client, "write_note", "approval.txt", "substituted request"), denied(-32031));
  assert.deepEqual(counts(), [1, 1]);
  await tool(client, "write_note", "approval.txt", "authoritative exact request");
  assert.deepEqual(counts(), [1, 2]);
  assert.equal(fixture.output("approval.txt"), "authoritative exact request");
  await assert.rejects(tool(client, "write_note", "second.txt"), denied(-32033));
  await assert.rejects(tool(client, "write_note", "approval.txt", "authoritative exact request"), denied(-32033));

  assert.equal(lifecycle(fixture, "terminate", 4).status, "terminated");
  lifecycle(fixture, "resume", 5, 1);
  await assert.rejects(tool(client, "write_note", "second.txt"), denied(-32032));
  assert.equal(fixture.exists("second.txt"), false);
  assert.deepEqual(counts(), [1, 2]);
  await client.close();

  const local = (name) => join(fixture.root, name);
  const exportItem = (action, name) => checked(fixture, ["evidence", action, "--config", fixture.configPath, "--out", local(name)]);
  exportItem("key", "key.json");
  exportItem("checkpoint", "checkpoint.json");
  exportItem("export", "workflow.json");
  const replayArgs = ["--bundle", local("workflow.json"), "--trusted-key", local("key.json"), "--checkpoint", local("checkpoint.json"), "--json"];
  const evidence = checked(fixture, ["evidence", "verify", ...replayArgs]);
  assert.equal(evidence.coverage, "valid_checkpoint_anchored");
  const rawHistory = readFileSync(local("workflow.json"), "utf8");
  const bundle = JSON.parse(rawHistory);
  assert.equal(rawHistory.includes("synthetic confidential fixture"), false);
  assert.deepEqual(bundle.receipts.filter(({ event }) => event.kind === "workflow_v1").map(({ event }) => event.status),
    ["configured", "created", "active", "paused", "active", "terminated"]);
  const edited = JSON.parse(rawHistory);
  edited.receipts.find(({ event }) => event.kind === "workflow_v1").event.identity = "0".repeat(64);
  writeFileSync(local("changed.json"), JSON.stringify(edited));
  checked(fixture, ["evidence", "verify", "--bundle", local("changed.json"), "--trusted-key", local("key.json"), "--json"], 3);
  const prefix = JSON.parse(rawHistory);
  prefix.receipts.pop();
  const last = prefix.receipts.at(-1);
  prefix.manifest.head = { sequence: last.body.sequence, commitment: hash("writwell.evidence.link.v1", last) };
  prefix.manifest_commitment = hash("writwell.evidence.manifest.v1", prefix.manifest);
  writeFileSync(local("prefix.json"), JSON.stringify(prefix));
  assert.equal(checked(fixture, ["evidence", "verify", "--bundle", local("prefix.json"), "--trusted-key", local("key.json"),
    "--checkpoint", local("checkpoint.json"), "--json"], 4).coverage, "valid_prefix_incomplete_checkpoint");

  const baseline = checked(fixture, ["replay", "baseline", ...replayArgs, "--contract", local("contract.yaml")]);
  assert.equal(baseline.status, "matched");
  assert.equal(baseline.workflow.final_status, "terminated");
  assert.ok(baseline.workflow.fixed_lifecycle_denials.length >= 3);
  writeFileSync(local("alternative.yaml"), policy.replace("denials:\n", `denials:\n  - ${JSON.stringify(exitSelector)}\n`));
  const alternate = checked(fixture, ["replay", "compare", ...replayArgs, "--mode", "sequential", "--contract", local("alternative.yaml")]);
  assert.equal(alternate.status, "compared");
  assert.equal(alternate.first_divergence, baseline.comparisons[0].sequence);
  assert.equal(alternate.comparisons[0].recorded_execution, "success");
  assert.ok(alternate.comparisons.some((result) => result.context === "hypothetical_continuation"));

  const scenario = { version: 2, contract: policy, session: "workflow-model", times: [0, 31], approval_seconds: 10,
    requests: [
      { payload: 1, request: { id: "read", selector: vaultSelector, flow: { kind: "local", classification: "confidential" } } },
      { payload: 2, request: { id: "export", selector: exitSelector, flow: { kind: "transfer", classification: "public", destination: "public-drop" } } },
    ],
    invariants: [{ kind: "workflow_dispatch_requires_active" }, { kind: "budget_safety" },
      { kind: "never_dispatch_transfer", destination: "public-drop", from: "confidential" }],
    bounds: { depth: 9, states: 2500, transitions: 9000 },
  };
  writeFileSync(local("restrictive.json"), JSON.stringify(scenario));
  const safe = checked(fixture, ["verify", "check", "--scenario", local("restrictive.json"), "--json"]);
  assert.match(safe.status, /^(no_counterexample_within_bounds|exhaustive_for_declared_finite_model)$/);
  const tight = checked(fixture, ["verify", "check", "--scenario", local("restrictive.json"), "--max-states", "1", "--json"], 4);
  assert.equal(tight.status, "inconclusive_resource_limit");
  scenario.contract = policy.replace("public-drop: public", "public-drop: confidential");
  writeFileSync(local("insecure.json"), JSON.stringify(scenario));
  const insecure = checked(fixture, ["verify", "check", "--scenario", local("insecure.json"), "--out", local("trace.json"), "--json"], 5);
  assert.equal(insecure.status, "counterexample_found");
  assert.equal(insecure.counterexample.trace.steps.length, 5);
  assert.equal(insecure.counterexample.trace.steps.at(-1).observation.dispatch, true);
  const reproduced = checked(fixture, ["verify", "reproduce", "--counterexample", local("trace.json"), "--json"]);
  assert.equal(reproduced.identity, insecure.counterexample.identity);
  assert.deepEqual(counts(), [1, 2]);
  t.diagnostic(JSON.stringify({ counts: { before: [1, 2], after: counts() }, receipts: evidence.receipt_count,
    baseline: baseline.comparisons.length, divergence: alternate.first_divergence,
    restrictive: [safe.explored_states, safe.explored_transitions],
    insecure: [insecure.explored_states, insecure.explored_transitions], counterexample: insecure.counterexample.trace.steps.length }));
});

test("protocol metadata cannot select a workflow or reset a trusted label", { timeout: 35_000 }, async (t) => {
  const { fixture, counts } = workflowFixture(t);
  const peer = raw(t, fixture);
  peer.send(request(1, "tools/list"));
  assert.ok((await peer.next()).result.tools.length > 1);
  lifecycle(fixture, "create", 0);
  lifecycle(fixture, "activate", 1);
  peer.send(request(2, "tools/call", { name: "read_confidential", arguments: { path: "confidential.txt", workflow: "different" } }));
  assert.ok((await peer.next()).error);
  peer.child.stdin.write('{"jsonrpc":"2.0","id":3,"id":4,"method":"tools/list"}\n');
  const ambiguous = await peer.next();
  assert.ok(ambiguous.error);
  peer.send(request(5, "tools/call", { name: "read_confidential", arguments: { path: "confidential.txt" } }));
  assert.equal((await peer.next()).result.structuredContent.note, "synthetic confidential fixture");
  peer.send(request(6, "tools/call", { name: "export_note", arguments: { path: "export.txt", value: "synthetic" },
    _meta: { "io.modelcontextprotocol/protocolVersion": "2026-07-28", workflow: "other", classification: "public" } }));
  assert.ok((await peer.next()).error);
  assert.deepEqual(counts(), [1, 0]);
});
