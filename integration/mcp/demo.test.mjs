import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import { createHash, createPublicKey, verify as verifySignature } from "node:crypto";
import {
  existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync,
} from "node:fs";
import { createConnection } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { test } from "node:test";
import { DatabaseSync } from "node:sqlite";
import { Client } from "@modelcontextprotocol/client";
import { StdioClientTransport } from "@modelcontextprotocol/client/stdio";

const binary = process.env.WRITWELL_BINARY || fileURLToPath(
  new URL("../../target/debug/writwell" + (process.platform === "win32" ? ".exe" : ""), import.meta.url),
);
const revision = "2026-07-28";
const entry = fileURLToPath(new URL("fixtures/server.mjs", import.meta.url));
const wireEntry = fileURLToPath(new URL("fixtures/wire-server.mjs", import.meta.url));
const referenceEntry = fileURLToPath(new URL("node_modules/@modelcontextprotocol/server-filesystem/dist/index.js", import.meta.url));
const template = new URL("fixtures/gateway.json", import.meta.url);
const contract = readFileSync(new URL("fixtures/contract.yaml", import.meta.url), "utf8").replaceAll("\r\n", "\n");

function command(fixture, args, options = {}) {
  return spawnSync(binary, args, { encoding: "utf8", timeout: 12_000, cwd: fixture.root, ...options });
}

function operator(fixture, args, options = {}) {
  const { credential, ...processOptions } = options;
  return command(fixture, [
    "operator", "--config", fixture.configPath,
    ...(credential ? ["--credential-file", credential] : []), ...args,
  ], processOptions);
}

function initialize(fixture) {
  if (fixture.initialized) return;
  const db = command(fixture, ["storage", "init", "--config", fixture.configPath,
    ...(fixture.captureReplay ? ["--capture-replay"] : []),
  ]);
  assert.equal(db.status, 0, db.stderr);
  assert.equal(JSON.parse(db.stdout).consumed, 0);
  const owner = operator(fixture, ["init"]);
  assert.equal(owner.status, 0, owner.stderr);
  fixture.initialized = true;
}

function cli(fixture, method) {
  if (method === "serve") initialize(fixture);
  return command(fixture, ["gateway", method, "--config", fixture.configPath]);
}

function setup(t, edits = {}) {
  const root = mkdtempSync(join(tmpdir(), "writwell-m2-"));
  const cleanup = [];
  t.after(async () => {
    try { for (const close of cleanup.reverse()) await close(); }
    finally { rmSync(root, { recursive: true, force: true, maxRetries: 4, retryDelay: 50 }); }
  });
  const config = JSON.parse(readFileSync(template, "utf8"));
  Object.assign(config.upstreams[0], {
    executable: process.execPath,
    args: edits.reference ? [referenceEntry, root] : [edits.wire ? wireEntry : entry, "normal"],
    working_directory: root,
    inherit_environment: process.platform === "win32" ? ["SystemRoot"] : [],
  });
  const configPath = join(root, "gateway.json");
  const fixture = {
    root, config, configPath, cleanup, captureReplay: edits.captureReplay,
    write: () => writeFileSync(configPath, JSON.stringify(config)),
    invocations: () => {
      const log = join(root, "invocations.jsonl");
      return existsSync(log) ? readFileSync(log, "utf8").trim().split("\n").map(JSON.parse) : [];
    },
    output: (path) => readFileSync(join(root, path), "utf8"),
    exists: (path) => existsSync(join(root, path)),
  };
  writeFileSync(join(root, "contract.yaml"), edits.contract ?? contract);
  fixture.write();
  const validation = cli(fixture, "validate");
  assert.equal(validation.status, 0, validation.stderr);
  assert.equal(fixture.exists("upstream.pid"), false, "offline validation did not spawn");
  const inspected = cli(fixture, "inspect");
  assert.equal(inspected.status, 0, inspected.stderr);
  const found = JSON.parse(inspected.stdout).tools;
  if (edits.reference) assert.ok(found.some((tool) => tool.tool === "write_file"));
  else assert.deepEqual(found.map((tool) => tool.tool).sort(), ["unbound_tool", "write_file"]);
  assert.deepEqual(fixture.invocations(), []);
  const pin = found.find((tool) => tool.tool === "write_file").fingerprint;
  assert.match(pin, /^[a-f0-9]{64}$/);
  for (const binding of config.bindings) {
    if (edits.reference || edits.wire) binding.fingerprint = pin;
    else assert.equal(binding.fingerprint, pin, "review the committed pin if the SDK fixture changes");
  }
  if (!edits.reference) config.upstreams[0].args[1] = edits.mode ?? "normal";
  if (edits.change) edits.change(config);
  fixture.write();
  return fixture;
}

async function connect(_t, fixture) {
  initialize(fixture);
  const client = new Client({ name: "writwell-integration", version: "1.0.0" }, {
    versionNegotiation: { mode: { pin: revision } },
  });
  const transport = new StdioClientTransport({
    command: binary, args: ["gateway", "serve", "--config", fixture.configPath],
    cwd: fixture.root, stderr: "pipe",
  });
  let stderr = "";
  transport.stderr.on("data", (chunk) => { stderr += chunk; });
  fixture.cleanup.push(() => client.close());
  await client.connect(transport, { timeout: 10_000 });
  // A pinned SDK connection can return before discovery and operator startup finish.
  await client.listTools({}, { timeout: 10_000 });
  return { client, diagnostics: () => stderr };
}

function request(id, method, params = {}) {
  return {
    jsonrpc: "2.0", id, method,
    params: { _meta: {
      "io.modelcontextprotocol/protocolVersion": revision,
      "io.modelcontextprotocol/clientCapabilities": {},
    }, ...params },
  };
}

function raw(_t, fixture, checkpoint) {
  initialize(fixture);
  const harness = fileURLToPath(new URL("../../target/debug/examples/m3_checkpoint" +
    (process.platform === "win32" ? ".exe" : ""), import.meta.url));
  const executable = checkpoint ? harness : binary;
  const args = checkpoint
    ? [fixture.configPath, checkpoint, join(fixture.root, "checkpoint")]
    : ["gateway", "serve", "--config", fixture.configPath];
  const child = spawn(executable, args, {
    cwd: fixture.root, stdio: ["pipe", "pipe", "pipe"],
  });
  child.stdin.on("error", () => {});
  let stderr = "";
  child.stderr.on("data", (chunk) => { stderr += chunk; });
  const exited = once(child, "exit");
  fixture.cleanup.push(async () => {
    child.stdin.end();
    if (!(await Promise.race([exited.then(() => true), delay(2_500, false, { ref: false })]))) child.kill();
    await exited;
  });
  const frames = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
  return {
    child, exited, diagnostics: () => stderr,
    send: (value) => child.stdin.write(JSON.stringify(value) + "\n"),
    next: async () => {
      const { value, done } = await frames.next();
      assert.equal(done, false, stderr);
      return JSON.parse(value);
    },
  };
}

function tool(client, name, path, value = "deterministic fixture\n") {
  return client.callTool({ name, arguments: { path, value } }, { timeout: 8_000 });
}

async function waitFor(check) {
  for (let attempt = 0; attempt < 200; attempt++) {
    if (check()) return;
    await delay(10);
  }
  assert.ok(check(), "timed out waiting for observed event");
}

test("official modern client receives a real write and denied paths never reach the instrumented upstream", { timeout: 20_000 }, async (t) => {
  const fixture = setup(t);
  const { client, diagnostics } = await connect(t, fixture);
  assert.equal(client.getProtocolEra(), "modern");
  assert.deepEqual((await client.listTools()).tools.map(({ name }) => name), ["export_note", "write_note"]);
  for (const [name, path, code] of [
    ["unknown", "unknown.txt", -32602],
    ["unbound_tool", "unbound.txt", -32602],
    ["write_note", "approval.txt", -32031],
    ["write_note", "other.txt", -32030],
  ]) {
    await assert.rejects(tool(client, name, path), (error) => error.code === code);
    assert.equal(fixture.invocations().length, 0);
  }
  await assert.rejects(tool(client, "write_note", 123), (error) => error.code === -32602);
  assert.equal(fixture.invocations().length, 0);

  const value = "deterministic fixture\n";
  const result = await tool(client, "write_note", "allowed.txt", value);
  assert.deepEqual(result.structuredContent, { written: "allowed.txt", bytes: Buffer.byteLength(value) });
  assert.deepEqual(result.content, [{ type: "text", text: "wrote allowed.txt" }]);
  const before = fixture.invocations();
  assert.deepEqual(before, [{ name: "write_file", path: "allowed.txt", value }]);
  assert.equal(fixture.output("allowed.txt"), value);
  for (const [name, path, code] of [
    ["write_note", "denied.txt", -32030],
    ["export_note", "export.txt", -32030],
    ["write_note", "second.txt", -32033],
  ]) {
    await assert.rejects(tool(client, name, path), (error) => error.code === code);
    assert.deepEqual(fixture.invocations(), before);
    assert.equal(fixture.exists(path), false);
  }
  await waitFor(() => diagnostics().includes('"reason":"budget_exhausted"'));
  assert.ok(diagnostics().includes('"reserved_dispatches":1'));
  assert.ok(diagnostics().includes('"reason":"insufficient_clearance"'));
  await client.close();
  t.diagnostic("MCP 2026-07-28 fixture wrote allowed.txt. Upstream invocations 1 before denial and 1 after denial. denied.txt absent. Reservations 1.");
});

test("a schema change blocks startup with no execution", { timeout: 20_000 }, (t) => {
  const fixture = setup(t, { mode: "changed" });
  const response = cli(fixture, "serve");
  assert.equal(response.status, 1, response.stderr);
  assert.match(response.stderr, /schema fingerprint mismatch/);
  assert.equal(response.stdout, "");
  assert.equal(fixture.invocations().length, 0);
});

test("a valid first call and malformed frames use only protocol stdout", { timeout: 20_000 }, async (t) => {
  const fixture = setup(t);
  const peer = raw(t, fixture);
  peer.child.stdin.write('{"jsonrpc":"2.0","id":1,"id":2,"method":"tools/call"}\n');
  assert.equal((await peer.next()).error.code, -32700);
  peer.send(request("spoof", "tools/call", { name: "write_note", action: "write", arguments: { path: "allowed.txt", value: "x" } }));
  assert.equal((await peer.next()).error.code, -32602);
  peer.send(request("continue", "tools/call", { name: "write_note", requestState: "opaque", arguments: { path: "allowed.txt", value: "x" } }));
  assert.equal((await peer.next()).error.code, -32602);
  assert.equal(fixture.invocations().length, 0);
  peer.send(request("valid", "tools/call", { name: "write_note", arguments: { path: "allowed.txt", value: "direct" } }));
  const allowed = await peer.next();
  assert.equal(allowed.id, "valid");
  assert.equal(allowed.result.structuredContent.written, "allowed.txt");
  peer.child.stdin.end();
  assert.deepEqual(await peer.exited, [0, null]);
  assert.equal(fixture.output("allowed.txt"), "direct");
});

async function assertReaped(fixture) {
  const pid = Number(fixture.output("upstream.pid"));
  await waitFor(() => {
    try { process.kill(pid, 0); } catch (error) { return error.code === "ESRCH"; }
    return false;
  });
}

test("independent MCP filesystem server 2.4.2 performs an authorized write", { timeout: 20_000 }, async (t) => {
  const fixture = setup(t, { reference: true });
  const { client } = await connect(t, fixture);
  assert.deepEqual((await client.listTools()).tools.map(({ name }) => name), ["export_note", "write_note"]);
  const result = await client.callTool({
    name: "write_note", arguments: { path: "allowed.txt", content: "independent MCP server\n" },
  }, { timeout: 8_000 });
  assert.equal(result.structuredContent.content, "Successfully wrote to allowed.txt");
  assert.equal(fixture.output("allowed.txt"), "independent MCP server\n");
  await assert.rejects(client.callTool({
    name: "write_note", arguments: { path: "denied.txt", content: "must stay absent" },
  }), (error) => error.code === -32030);
  assert.equal(fixture.exists("denied.txt"), false);
});

test("concurrent requests are bounded and replies stay correlated", { timeout: 20_000 }, async (t) => {
  const fixture = setup(t, { mode: "hold" });
  const peer = raw(t, fixture);
  const invoke = (id, path) => peer.send(request(id, "tools/call", { name: "write_note", arguments: { path, value: id } }));
  invoke("first", "allowed.txt");
  await waitFor(() => fixture.invocations().length === 1);
  invoke("second", "second.txt");
  const busy = await peer.next();
  assert.equal(busy.id, "second");
  assert.equal(busy.error.code, -32036);
  writeFileSync(join(fixture.root, "release"), "");
  const first = await peer.next();
  assert.equal(first.id, "first");
  assert.deepEqual(first.result.structuredContent, { written: "allowed.txt", bytes: 5 });
  invoke("second", "second.txt");
  assert.equal((await peer.next()).error.code, -32033);
  assert.equal(fixture.invocations().length, 1);
  peer.child.stdin.end();
  assert.deepEqual(await peer.exited, [0, null]);
  await assertReaped(fixture);
});

test("duplicate in-flight IDs, cancellation, and EOF terminate their own child", { timeout: 30_000 }, async (t) => {
  for (const mode of ["duplicate", "cancellation", "eof"]) {
    const fixture = setup(t, { mode: "hang", change: (cfg) => { cfg.limits.request_ms = 8_000; } });
    const peer = raw(t, fixture);
    const call = request("active", "tools/call", { name: "write_note", arguments: { path: "allowed.txt", value: mode } });
    peer.send(call);
    await waitFor(() => fixture.invocations().length === 1);
    if (mode === "duplicate") peer.send(call);
    if (mode === "cancellation") peer.send({ jsonrpc: "2.0", method: "notifications/cancelled", params: { requestId: "active" } });
    if (mode === "eof") peer.child.stdin.end();
    assert.deepEqual(await peer.exited, [mode === "duplicate" ? 1 : 0, null]);
    await assertReaped(fixture);
    assert.equal(fixture.invocations().length, 1);
    assert.equal(fixture.exists("allowed.txt"), false);
  }
});

test("timeout and crash retain reservations and never retry", { timeout: 20_000 }, async (t) => {
  for (const mode of ["hang", "crash"]) {
    const fixture = setup(t, { mode, change: (cfg) => { cfg.limits.request_ms = 1_250; } });
    const peer = raw(t, fixture);
    const invoke = (id) => peer.send(request(id, "tools/call", { name: "write_note", arguments: { path: "allowed.txt", value: id } }));
    invoke("initial");
    const failure = await peer.next();
    assert.equal(failure.id, "initial");
    assert.deepEqual(failure.error.data, { outcome: "execution_unknown" });
    assert.equal(failure.error.code, -32035);
    assert.match(peer.diagnostics(), /"reserved_dispatches":1/);
    invoke("next");
    assert.equal((await peer.next()).error.code, -32034);
    assert.equal(fixture.invocations().length, 1);
    await assertReaped(fixture);
    peer.child.stdin.end();
    assert.deepEqual(await peer.exited, [0, null]);
  }
});

test("tool errors retain their result form while child stderr is drained", { timeout: 20_000 }, async (t) => {
  for (const mode of ["tool-error", "noisy"]) {
    const fixture = setup(t, { mode });
    const { client, diagnostics } = await connect(t, fixture);
    const result = await tool(client, "write_note", "allowed.txt");
    assert.equal(result.isError, mode === "tool-error");
    assert.equal(fixture.invocations().length, 1);
    assert.equal(fixture.exists("allowed.txt"), mode === "noisy");
    assert.equal(diagnostics().includes("synthetic log"), false);
    if (mode === "tool-error") {
      assert.deepEqual(result.content, [{ type: "text", text: "Upstream tool reported an error" }]);
    }
    await client.close();
  }
});

test("invalid upstream outcomes and continuations are never successful or retried", { timeout: 30_000 }, async (t) => {
  for (const mode of ["wrong-id", "malformed", "closed-stdout", "large", "input-required"]) {
    const fixture = setup(t, { wire: true, mode });
    const peer = raw(t, fixture);
    peer.send(request("call", "tools/call", { name: "write_note", arguments: { path: "allowed.txt", value: "wire" } }));
    const outcome = await peer.next();
    assert.equal(outcome.id, "call");
    assert.equal(outcome.error.code, -32035);
    assert.deepEqual(outcome.error.data, { outcome: "execution_unknown" });
    assert.equal(outcome.result, undefined);
    assert.equal(fixture.invocations().length, 1);
    assert.equal(fixture.exists("allowed.txt"), false);
    peer.child.stdin.end();
    assert.deepEqual(await peer.exited, [0, null]);
    await assertReaped(fixture);
  }
});

test("startup fails closed on repeated pagination cursors or unusable configuration", { timeout: 20_000 }, (t) => {
  const fixture = setup(t, { wire: true, mode: "loop" });
  const loop = cli(fixture, "serve");
  assert.equal(loop.status, 1, loop.stderr);
  assert.equal(loop.stdout, "");
  assert.match(loop.stderr, /Protocol/);
  assert.equal(fixture.invocations().length, 0);
  fixture.config.bindings.push(fixture.config.bindings[0]);
  fixture.write();
  assert.equal(cli(fixture, "validate").status, 3);
});

test("live session expiry rejects dispatch", { timeout: 20_000 }, async (t) => {
  const short = contract.replace("max_dispatches: 1", "max_dispatches: 1\n  max_duration_seconds: 1");
  const fixture = setup(t, { contract: short });
  const peer = raw(t, fixture);
  peer.send(request("ready", "server/discover"));
  assert.deepEqual((await peer.next()).result.supportedVersions, [revision]);
  await delay(1_100);
  peer.send(request("expired", "tools/call", { name: "write_note", arguments: { path: "allowed.txt", value: "x" } }));
  assert.equal((await peer.next()).error.code, -32032);
  assert.equal(fixture.invocations().length, 0);
  peer.child.stdin.end();
  assert.deepEqual(await peer.exited, [0, null]);
});

test("a duplicate upstream response cannot satisfy another request", { timeout: 20_000 }, async (t) => {
  const fixture = setup(t, { wire: true, mode: "duplicate-response" });
  const peer = raw(t, fixture);
  const invoke = (id, path) => peer.send(request(id, "tools/call", { name: "write_note", arguments: { path, value: "x" } }));
  invoke("one", "allowed.txt");
  assert.equal((await peer.next()).id, "one");
  invoke("two", "second.txt");
  const second = await peer.next();
  assert.equal(second.id, "two");
  assert.equal(second.error.code, -32034);
  assert.equal(fixture.invocations().length, 1);
  peer.child.stdin.end();
  assert.deepEqual(await peer.exited, [0, null]);
  await assertReaped(fixture);
});

test("identical upstream tool names stay isolated across configured server identities", { timeout: 20_000 }, async (t) => {
  const fixture = setup(t);
  const secondary = join(fixture.root, "secondary");
  mkdirSync(secondary);
  fixture.config.upstreams.push({ ...fixture.config.upstreams[0], id: "secondary", working_directory: secondary });
  fixture.config.bindings.push({ ...fixture.config.bindings[0], name: "secondary_writer", server: "secondary" });
  fixture.write();
  const inspected = cli(fixture, "inspect");
  assert.equal(inspected.status, 0, inspected.stderr);
  const secondaryPin = JSON.parse(inspected.stdout).tools.find(
    (tool) => tool.tool === "write_file" && tool.server === "secondary",
  ).fingerprint;
  assert.notEqual(secondaryPin, fixture.config.bindings[0].fingerprint);
  fixture.config.bindings.at(-1).fingerprint = secondaryPin;
  fixture.write();

  const { client } = await connect(t, fixture);
  await assert.rejects(tool(client, "secondary_writer", "allowed.txt"), (error) => error.code === -32030);
  assert.equal(existsSync(join(secondary, "invocations.jsonl")), false);
  const allowed = await tool(client, "write_note", "allowed.txt");
  assert.equal(allowed.structuredContent.written, "allowed.txt");
  assert.equal(fixture.invocations().length, 1);
  assert.equal(existsSync(join(secondary, "allowed.txt")), false);
});

test("a startup exit and oversized downstream frame close without dispatch", { timeout: 20_000 }, async (t) => {
  const exited = setup(t, { mode: "startup-exit" });
  const startup = cli(exited, "serve");
  assert.equal(startup.status, 1, startup.stderr);
  assert.equal(startup.stdout, "");
  assert.equal(exited.invocations().length, 0);

  const fixture = setup(t);
  const peer = raw(t, fixture);
  peer.send(request("ready", "server/discover"));
  assert.equal((await peer.next()).id, "ready");
  peer.child.stdin.write(" ".repeat(fixture.config.limits.request_bytes + 1) + "\n");
  assert.deepEqual(await peer.exited, [1, null]);
  assert.match(peer.diagnostics(), /downstream framing or transport failure/);
  assert.equal(fixture.invocations().length, 0);
  await assertReaped(fixture);
});

function checkedOperator(fixture, args, options) {
  const result = operator(fixture, args, options);
  assert.equal(result.status, 0, result.stderr);
  return JSON.parse(result.stdout);
}

async function pending(client, value) {
  let challenge;
  await assert.rejects(tool(client, "write_note", "approval.txt", value), (error) => {
    assert.equal(error.code, -32031);
    challenge = error.data.challenge;
    return typeof challenge === "string";
  });
  return challenge;
}

function approveRequest(fixture, challenge, options = {}) {
  return checkedOperator(fixture, ["approvals", "approve", challenge], {
    input: `APPROVE ${challenge}\n`, ...options,
  });
}

const threeSlots = contract.replace("max_dispatches: 1", "max_dispatches: 3");

test("durable budget and confidentiality survive a real gateway restart", { timeout: 30_000 }, async (t) => {
  const policy = contract.replace("max_dispatches: 1", "max_dispatches: 2").replace(
    "denials:", "  - {server: fixture, tool: write_file, action: write, resource: third.txt}\ndenials:",
  );
  const fixture = setup(t, { contract: policy });
  const first = await connect(t, fixture);
  await tool(first.client, "write_note", "allowed.txt", "first");
  assert.equal(checkedOperator(fixture, ["status"]).consumed, 1);
  assert.equal(fixture.invocations().length, 1);
  await first.client.close();
  const restarted = await connect(t, fixture);
  const before = checkedOperator(fixture, ["sessions", "inspect"]);
  assert.equal(before.consumed, 1);
  assert.equal(before.remaining, 1);
  const deniedTransfer = tool(restarted.client, "export_note", "export.txt", "lower class");
  await assert.rejects(deniedTransfer, (error) => error.code === -32030);
  assert.equal(before.confidentiality, "confidential");
  await tool(restarted.client, "write_note", "second.txt", "second");
  assert.equal(checkedOperator(fixture, ["status"]).consumed, 2);
  await assert.rejects(tool(restarted.client, "write_note", "third.txt", "third"), (error) => error.code === -32033);
  assert.equal(fixture.invocations().length, 2);
  assert.equal(fixture.output("allowed.txt"), "first");
  assert.equal(fixture.output("second.txt"), "second");
  assert.equal(fixture.exists("third.txt"), false);
  t.diagnostic("Budget before first restart 1/2; after restart 1/2; after second write 2/2; third write denied with upstream count 2.");
});

test("a real operator reviews one durable challenge and exact retry executes once", { timeout: 30_000 }, async (t) => {
  const fixture = setup(t, { contract: threeSlots });
  const first = await connect(t, fixture);
  const challenge = await pending(first.client, "reviewed payload");
  assert.equal(fixture.invocations().length, 0);
  const failedConfirmation = operator(fixture, ["approvals", "approve", challenge], { input: "approve anything\n" });
  assert.equal(failedConfirmation.status, 1);
  assert.match(failedConfirmation.stderr, /confirmation did not match/);
  await first.client.close();

  const restarted = await connect(t, fixture);
  const detail = checkedOperator(fixture, ["approvals", "show", challenge]);
  assert.equal(detail.approval, "pending");
  assert.equal(detail.binding.selector.resource, "approval.txt");
  assert.equal(detail.binding.selector.server, "fixture");
  assert.equal(detail.binding.selector.tool, "write_file");
  assert.deepEqual(detail.argument_names, ["path", "value"]);
  assert.equal(JSON.stringify(detail).includes("reviewed payload"), false);
  assert.equal(approveRequest(fixture, challenge).approval, "approved");

  const substituted = await pending(restarted.client, "substitute payload");
  assert.notEqual(substituted, challenge);
  assert.equal(fixture.invocations().length, 0);
  const allowed = await tool(restarted.client, "write_note", "approval.txt", "reviewed payload");
  assert.equal(allowed.structuredContent.written, "approval.txt");
  assert.equal(fixture.output("approval.txt"), "reviewed payload");
  const execution = checkedOperator(fixture, ["executions", "show", challenge]);
  assert.equal(execution.approval, "consumed");
  assert.equal(execution.phase, "success");
  assert.deepEqual(execution.events.map(({ state }) => state), ["pending", "approved", "consumed"]);
  assert.equal(execution.events[1].actor, "operator");
  await restarted.client.close();

  const replay = await connect(t, fixture);
  await assert.rejects(tool(replay.client, "write_note", "approval.txt", "reviewed payload"), (error) => error.code === -32030);
  assert.equal(fixture.invocations().length, 1);
  assert.equal(checkedOperator(fixture, ["status"]).consumed, 1);
  t.diagnostic("Pending approval survived restart; substituted payload stayed pending; reviewed payload invoked upstream once; replay after restart added zero invocations.");
});

test("approved digest cannot authorize a different tool, resource or alias; termination persists", { timeout: 30_000 }, async (t) => {
  const fixture = setup(t, {
    contract: threeSlots,
    change: (config) => config.bindings.push({ ...config.bindings[0], name: "alternate_writer" }),
  });
  const first = await connect(t, fixture);
  const challenge = await pending(first.client, "confirmed");
  approveRequest(fixture, challenge);
  for (const [name,path,code] of [
    ["unbound_tool","approval.txt",-32602],
    ["write_note","outside-policy.txt",-32030],
    ["alternate_writer","approval.txt",-32031],
    ["export_note","approval.txt",-32030],
  ]) {
    await assert.rejects(tool(first.client,name,path,"confirmed"), (error) => error.code === code);
    assert.equal(fixture.invocations().length,0);
  }
  assert.equal(checkedOperator(fixture, ["sessions","terminate"]).status,"terminated");
  await first.client.close();
  const next = await connect(t, fixture);
  await assert.rejects(tool(next.client,"write_note","approval.txt","confirmed"), (error) => error.code === -32032);
  assert.equal(checkedOperator(fixture, ["status"]).consumed,0);
  assert.equal(fixture.exists("approval.txt"),false);
});

test("missing, invalid, forged and rotated authority cannot approve", { timeout: 35_000 }, async (t) => {
  const fixture = setup(t, { contract: threeSlots });
  initialize(fixture);
  const directory = join(fixture.root,"security");
  const current = join(directory,"operator.credential");
  const old = join(directory,"old.credential");
  const wrong = join(directory,"wrong.credential");
  writeFileSync(old,readFileSync(current),{mode:0o600});
  writeFileSync(wrong,Buffer.alloc(32,2),{mode:0o600});
  assert.equal(checkedOperator(fixture,["rotate"]).operator,"rotated");
  const peer = raw(t,fixture);
  peer.send(request("ready","server/discover"));
  assert.equal((await peer.next()).id,"ready");
  const spoof = request("approval","tools/call",{ name:"write_note",arguments:{path:"approval.txt",value:"fixture"} });
  spoof.params._meta["writwell/approved"] = true;
  peer.send(spoof);
  const pendingReply = await peer.next();
  assert.equal(pendingReply.error.code,-32031);
  const id = pendingReply.error.data.challenge;
  const input = `APPROVE ${id}\n`;
  for (const credential of [join(directory,"absent.credential"),wrong,old]) {
    assert.equal(operator(fixture,["approvals","approve",id],{credential,input}).status,1);
  }
  assert.equal(operator(fixture,["approvals","approve","req-nonexistent"],{ input }).status,1);
  assert.equal(operator(fixture,["approvals","approve",id,"extra"],{ input }).status,2);
  const endpoint = readFileSync(join(directory,".operator-endpoint"),"utf8");
  const socket = createConnection({ host:"127.0.0.1",port:Number(endpoint.split(":").at(-1)) });
  socket.on("error",() => {});
  t.after(() => socket.destroy());
  await once(socket,"connect");
  const frames = createInterface({input:socket})[Symbol.asyncIterator]();
  socket.write(JSON.stringify({nonce:"0".repeat(64)})+"\n");
  assert.match((await frames.next()).value,/"proof"/);
  const closed = once(socket,"close");
  socket.write(JSON.stringify({
    body:{operation:"review",id,digest:"0".repeat(64),action:"approve"},proof:"0".repeat(64),
  })+"\n");
  await closed;
  assert.equal(checkedOperator(fixture,["approvals","show",id]).approval,"pending");
  assert.equal(fixture.invocations().length,0);
  assert.equal(checkedOperator(fixture,["approvals","deny",id]).approval,"denied");
  spoof.id = "denied-retry";
  peer.send(spoof);
  assert.equal((await peer.next()).error.code,-32030);
  assert.equal(fixture.invocations().length,0);
});

test("overlapping exact approval submissions consume only one grant and dispatch once", { timeout: 30_000 }, async (t) => {
  const fixture = setup(t,{contract:threeSlots,mode:"hold"});
  const peer = raw(t,fixture);
  const invoke = (id) => peer.send(request(id,"tools/call",{
    name:"write_note",arguments:{path:"approval.txt",value:"once"},
  }));
  invoke("pending");
  const challenge = (await peer.next()).error.data.challenge;
  approveRequest(fixture,challenge);
  invoke("one");
  await waitFor(() => fixture.invocations().length===1);
  invoke("two");
  const busy = await peer.next();
  assert.equal(busy.id,"two");
  assert.equal(busy.error.code,-32036);
  writeFileSync(join(fixture.root,"release"),"");
  const result = await peer.next();
  assert.equal(result.id,"one");
  assert.equal(result.result.structuredContent.written,"approval.txt");
  invoke("replay");
  assert.equal((await peer.next()).error.code,-32030);
  assert.equal(fixture.invocations().length,1);
  const history = checkedOperator(fixture,["approvals","show",challenge]);
  assert.equal(history.events.filter((event) => event.state==="consumed").length,1);
  assert.equal(checkedOperator(fixture,["status"]).consumed,1);
});

async function readyGateway(t,fixture,checkpoint) {
  const peer = raw(t,fixture,checkpoint);
  peer.send(request("ready","server/discover"));
  assert.equal((await peer.next()).id,"ready");
  return peer;
}

async function killed(peer) {
  assert.equal(peer.child.kill("SIGKILL"),true);
  const [status,signal] = await peer.exited;
  assert.ok(signal || status !== 0);
}

test("real process kills before commit, after reservation, after send and after observing success recover safely", { timeout: 65_000 }, async (t) => {
  for (const window of ["before-reservation","reserved","after-send","observed"]) {
    const fixture = setup(t,{contract:threeSlots,mode:window==="after-send"?"hold":"normal"});
    const approval = window==="reserved";
    const path = approval ? "approval.txt" : "allowed.txt";
    const value = `crash fixture ${window}`;
    let challenge;
    if (approval) {
      const {client} = await connect(t,fixture);
      challenge = await pending(client,value);
      approveRequest(fixture,challenge);
      await client.close();
    }
    const peer = await readyGateway(t,fixture,window==="after-send"?undefined:window);
    const arguments_ = {path,value};
    peer.send(request("call","tools/call",{name:"write_note",arguments:arguments_}));
    await waitFor(() => window==="after-send" ? fixture.invocations().length===1 : fixture.exists("checkpoint"));
    const count = ["before-reservation","reserved"].includes(window) ? 0 : 1;
    assert.equal(fixture.invocations().length,count);
    if (window==="observed") assert.equal(fixture.output(path),value);
    if (approval) assert.equal(fixture.exists(path),false);
    await killed(peer);
    if (window==="after-send") writeFileSync(join(fixture.root,"release"),"");
    await assertReaped(fixture);

    const recovered = await readyGateway(t,fixture);
    const status = checkedOperator(fixture,["status"]);
    const ledger = checkedOperator(fixture,["executions","list"]).entries;
    if (window==="before-reservation") {
      assert.deepEqual(ledger,[]);
      assert.equal(status.consumed,0);
    } else {
      assert.equal(ledger.length,1);
      assert.equal(ledger[0].phase,"recovered_unknown");
      assert.equal(ledger[0].reason,"unfinished_at_restart");
      assert.equal(status.consumed,1);
      assert.equal(status.remaining,2);
      assert.equal(status.unknown,1);
      assert.equal(status.confidentiality,"confidential");
      if (approval) {
        assert.equal(ledger[0].id,challenge);
        assert.equal(ledger[0].approval,"consumed");
        assert.deepEqual(ledger[0].revision,1);
      }
      recovered.send(request("retry","tools/call",{name:"write_note",arguments:arguments_}));
      assert.equal((await recovered.next()).error.code,-32030);
    }
    assert.equal(fixture.invocations().length,count);
    recovered.child.stdin.end();
    assert.deepEqual(await recovered.exited,[0,null]);
    t.diagnostic(`Killed at ${window}; consumed=${status.consumed}; recovered_unknown=${status.unknown}; upstream count=${count} before and after recovery.`);
  }
});

test("locked, corrupt, missing, mismatched and already-owned storage prevents dispatch", { timeout: 40_000 }, async (t) => {
  const fixture = setup(t,{contract:threeSlots});
  const fail = () => command(fixture,["gateway","serve","--config",fixture.configPath]);
  assert.equal(fail().status,1);
  assert.equal(fixture.exists("security"),false);
  const peer = await readyGateway(t,fixture);
  assert.match(fail().stderr,/another gateway owns/);
  const dbPath = join(fixture.root,"security","writwell.sqlite");
  const external = new DatabaseSync(dbPath);
  external.exec("BEGIN IMMEDIATE");
  peer.send(request("locked","tools/call",{name:"write_note",arguments:{path:"allowed.txt",value:"no lock bypass"}}));
  assert.equal((await peer.next()).error.code,-32032);
  external.exec("ROLLBACK");
  external.close();
  assert.equal(checkedOperator(fixture,["status"]).consumed,0);
  assert.equal(fixture.invocations().length,0);
  peer.child.stdin.end();
  assert.deepEqual(await peer.exited,[0,null]);

  const original = fixture.config.session_id;
  fixture.config.session_id="wrong-session";
  fixture.write();
  assert.match(fail().stderr,/incompatible/);
  fixture.config.session_id=original;
  fixture.config.bindings[0].flow.classification="restricted";
  fixture.write();
  assert.match(fail().stderr,/incompatible/);
  fixture.config.bindings[0].flow.classification="confidential";
  fixture.write();
  writeFileSync(join(fixture.root,"contract.yaml"),threeSlots.replace("Exercise","Change"));
  assert.match(fail().stderr,/incompatible/);
  writeFileSync(join(fixture.root,"contract.yaml"),threeSlots);

  const schema = new DatabaseSync(dbPath);
  schema.exec("PRAGMA user_version=99");
  schema.close();
  assert.match(fail().stderr,/incompatible/);
  writeFileSync(dbPath,"synthetic invalid database");
  const corrupted = fail();
  assert.equal(corrupted.status,1);
  assert.equal(corrupted.stdout,"");
  assert.equal(fixture.invocations().length,0);
  assert.equal(fixture.exists("allowed.txt"),false);
});

test("revoked and expired challenges stay non-executable", { timeout: 30_000 }, async (t) => {
  const fixture = setup(t,{contract:threeSlots,change:(config)=>{config.security.approval_seconds=3;}});
  const {client} = await connect(t,fixture);
  const revoked = await pending(client,"revoke this");
  approveRequest(fixture,revoked);
  assert.equal(checkedOperator(fixture,["approvals","revoke",revoked]).approval,"revoked");
  await assert.rejects(tool(client,"write_note","approval.txt","revoke this"),(error)=>error.code===-32030);
  const expired = await pending(client,"expire this");
  await delay(3_100);
  await assert.rejects(tool(client,"write_note","approval.txt","expire this"),(error)=>error.code===-32030);
  assert.equal(checkedOperator(fixture,["approvals","show",expired]).approval,"expired");
  assert.equal(operator(fixture,["approvals","approve",expired],{input:`APPROVE ${expired}\n`}).status,1);
  assert.equal(fixture.invocations().length,0);
});

function checked(fixture, args, status = 0) {
  const invocation = command(fixture, args);
  assert.equal(invocation.status, status, invocation.stderr || invocation.stdout);
  return JSON.parse(invocation.stdout);
}

function canonicalJson(value) {
  if (Array.isArray(value)) return value.map(canonicalJson);
  if (value && typeof value === "object") {
    return Object.fromEntries(Object.keys(value).sort().map((key) => [key, canonicalJson(value[key])]));
  }
  return value;
}

function commitment(domain, value) {
  return createHash("sha256").update(domain).update(Buffer.from([0]))
    .update(JSON.stringify(canonicalJson(value)), "utf8").digest("hex");
}

function signedPrefix(bundle, limit) {
  const receipts = bundle.receipts.slice(0, limit);
  const last = receipts.at(-1);
  const manifest = { ...bundle.manifest, head: {
    sequence: last.body.sequence,
    commitment: commitment("writwell.evidence.link.v1", last),
  } };
  return { ...bundle, manifest, receipts,
    manifest_commitment: commitment("writwell.evidence.manifest.v1", manifest),
  };
}

const fourSlots = contract.replace("max_dispatches: 1", "max_dispatches: 4").replace(
  "denials:", "  - {server: fixture, tool: write_file, action: write, resource: fourth.txt}\ndenials:",
).replace("public-drop: public", "public-drop: confidential");

const builtIns = [
  "authorization_safety", "explicit_deny_precedence", "budget_safety", "approval_necessity",
  "single_use_approval", "approval_binding", "confidentiality_monotonicity", "destination_clearance",
  "session_termination", "duplicate_protection", "recovery_safety",
].map((kind) => ({ kind }));

function scenario(policy, invariant) {
  const operation = (id, resource, payload, action = "write") => ({
    request: { id, selector: { server: "fixture", tool: "write_file", action, resource },
      flow: action === "export"
        ? { kind: "transfer", classification: "public", destination: "public-drop" }
        : { kind: "local", classification: "confidential" } },
    payload,
  });
  return {
    version: 1, contract: policy, session: "finite-fixture", times: [1, 4, 15, 10000],
    approval_seconds: 5, bounds: { depth: 7, states: 30000, transitions: 200000 },
    requests: [operation("write", "allowed.txt", 1), operation("approval", "approval.txt", 2),
      operation("substitute", "approval.txt", 3), operation("export", "export.txt", 4, "export")],
    invariants: [...builtIns, invariant],
  };
}

test("real signed evidence verifies offline, detects tampering, drives replay and reproduces a bounded counterexample", { timeout: 100_000 }, async (t) => {
  const fixture = setup(t, { contract: fourSlots, captureReplay: true });
  const { client } = await connect(t, fixture);
  const secret = "isolated argument sentinel";
  await tool(client, "write_note", "allowed.txt", secret);
  await assert.rejects(tool(client, "write_note", "denied.txt", secret), (error) => error.code === -32030);
  assert.equal(fixture.invocations().length, 1);
  assert.equal(fixture.exists("denied.txt"), false);
  const challenge = await pending(client, secret);
  assert.equal(fixture.invocations().length, 1);
  approveRequest(fixture, challenge);
  await tool(client, "write_note", "approval.txt", secret);
  await tool(client, "export_note", "export.txt", secret);
  assert.equal(checkedOperator(fixture, ["status"]).consumed, 3);
  await client.close();

  const crashing = await readyGateway(t, fixture, "observed");
  crashing.send(request("uncertain", "tools/call", { name: "write_note",
    arguments: { path: "second.txt", value: secret } }));
  await waitFor(() => fixture.exists("checkpoint"));
  assert.equal(fixture.output("second.txt"), secret);
  assert.equal(fixture.invocations().length, 4);
  await killed(crashing);
  await assertReaped(fixture);

  const restarted = await connect(t, fixture);
  await assert.rejects(tool(restarted.client, "write_note", "fourth.txt", secret), (error) => error.code === -32033);
  assert.equal(checkedOperator(fixture, ["status"]).unknown, 1);
  assert.equal(fixture.invocations().length, 4);
  await restarted.client.close();

  const evidenceFile = join(fixture.root, "receipts.json");
  const keyFile = join(fixture.root, "public.json");
  const checkpoint = join(fixture.root, "independent-checkpoint.json");
  checked(fixture, ["evidence", "key", "--config", fixture.configPath, "--out", keyFile]);
  const manifest = checked(fixture, ["evidence", "export", "--config", fixture.configPath, "--out", evidenceFile]);
  checked(fixture, ["evidence", "checkpoint", "--config", fixture.configPath, "--out", checkpoint]);
  const text = readFileSync(evidenceFile, "utf8");
  assert.equal(text.includes(secret), false);
  assert.equal(text.includes(fixture.root), false);
  assert.equal(text.includes("structuredContent"), false);
  const bundle = JSON.parse(text);
  assert.equal(bundle.receipts.length, 20);
  assert.deepEqual(manifest.head, bundle.manifest.head);
  const outcome = (state) => bundle.receipts.filter(({ event }) => event.kind === "execution" && event.state === state);
  assert.equal(outcome("success").length, 3);
  assert.equal(outcome("recovered_unknown").length, 1);
  assert.equal(bundle.receipts.filter(({ event }) => event.kind === "approval" && event.change === "consumed").length, 1);
  assert.equal(bundle.receipts.find(({ event }) => event.kind === "authorization" && event.reason === "explicit_deny").event.disposition, "denied");
  assert.equal(bundle.receipts.at(-1).event.reason, "budget_exhausted");

  // Independently verify a production signature and event hash with Node crypto.
  const first = bundle.receipts[0];
  const verifyKey = createPublicKey({ key: Buffer.from("302a300506032b6570032100" + bundle.key.public_key, "hex"),
    type: "spki", format: "der" });
  assert.equal(first.body.event_commitment, commitment("writwell.evidence.event.v1", first.event));
  assert.ok(verifySignature(null, Buffer.from(commitment("writwell.evidence.receipt-signature.v1", first.body), "hex"),
    verifyKey, Buffer.from(first.signature, "hex")));

  rmSync(join(fixture.root, "security"), { recursive: true, force: true });
  const evidenceArgs = (file) => ["--bundle", file, "--trusted-key", keyFile, "--json"];
  const verify = (file, status = 0, anchor = []) => checked(fixture, ["evidence", "verify", ...evidenceArgs(file), ...anchor], status);
  const anchor = ["--checkpoint", checkpoint];
  const anchored = verify(evidenceFile, 0, anchor);
  assert.equal(anchored.coverage, "valid_checkpoint_anchored");
  assert.equal(anchored.receipt_count, 20);
  assert.deepEqual(anchored.head, manifest.head);

  const prefixPath = join(fixture.root, "prefix.json");
  writeFileSync(prefixPath, JSON.stringify(signedPrefix(bundle, bundle.receipts.length - 1)));
  assert.equal(verify(prefixPath).coverage, "valid_unanchored");
  assert.equal(verify(prefixPath, 4, anchor).coverage, "valid_prefix_incomplete_checkpoint");

  const wrongFixture = setup(t);
  initialize(wrongFixture);
  const wrongKey = join(wrongFixture.root, "other-key.json");
  const otherBundle = join(wrongFixture.root, "other-chain.json");
  checked(wrongFixture, ["evidence", "key", "--config", wrongFixture.configPath, "--out", wrongKey]);
  checked(wrongFixture, ["evidence", "export", "--config", wrongFixture.configPath, "--out", otherBundle]);
  assert.equal(checked(fixture, ["evidence", "verify", "--bundle", evidenceFile, "--trusted-key", wrongKey, "--json"], 3).status, "invalid");
  const noCapture = checked(wrongFixture, ["replay", "baseline", "--bundle", otherBundle, "--trusted-key", wrongKey,
    "--contract", join(wrongFixture.root, "contract.yaml"), "--json"], 4);
  assert.equal(noCapture.finding, "missing_authorization_metadata");
  const other = JSON.parse(readFileSync(otherBundle, "utf8"));
  for (const [label, modify] of [
    ["tampered", (value) => { value.receipts[2].event.reason = "default_deny"; }],
    ["reordered", (value) => { [value.receipts[1], value.receipts[2]] = [value.receipts[2], value.receipts[1]]; }],
    ["interior-deleted", (value) => { value.receipts.splice(2, 1); }],
    ["substituted", (value) => { value.receipts[1] = other.receipts[1]; }],
  ]) {
    const altered = structuredClone(bundle);
    modify(altered);
    const path = join(fixture.root, label + ".json");
    writeFileSync(path, JSON.stringify(altered));
    assert.equal(verify(path, 3, anchor).status, "invalid", label);
  }

  const baselineArgs = ["replay", "baseline", ...evidenceArgs(evidenceFile), ...anchor, "--contract", join(fixture.root, "contract.yaml")];
  const baseline = checked(fixture, baselineArgs);
  assert.equal(baseline.status, "matched");
  assert.equal(baseline.first_divergence, null);
  assert.equal(baseline.comparisons.length, 7);
  assert.deepEqual(baseline.comparisons.map(({ original }) => original.disposition),
    ["reserved", "denied", "pending", "reserved", "reserved", "reserved", "denied"]);
  assert.equal(baseline.comparisons[0].recomputed.confidentiality, "confidential");
  assert.equal(baseline.comparisons[5].recorded_execution, "recovered_unknown");
  const compare = (name, policy, mode) => {
    const path = join(fixture.root, name + ".yaml");
    writeFileSync(path, policy);
    return checked(fixture, ["replay", "compare", ...evidenceArgs(evidenceFile), ...anchor,
      "--contract", path, "--mode", mode]);
  };
  const stricter = compare("stricter", fourSlots.replace("denials:\n", "denials:\n  - {server: fixture, tool: write_file, action: write, resource: allowed.txt}\n"), "sequential");
  assert.equal(stricter.first_divergence, baseline.comparisons[0].sequence);
  assert.equal(stricter.comparisons[0].recomputed.reason, "explicit_deny");
  assert.equal(stricter.comparisons[0].recorded_execution, "success");
  assert.equal(stricter.comparisons[1].context, "hypothetical_continuation");
  assert.equal(stricter.comparisons[3].recomputed.disposition, "pending");
  const permissive = compare("permissive", fourSlots.replace(/denials:\r?\n[^\n]*\n/, "denials: []\n"), "independent");
  assert.equal(permissive.comparisons[1].recomputed.verdict, "allow");
  assert.equal(permissive.comparisons[1].recorded_execution, null);
  assert.equal(permissive.comparisons[1].alternative_execution, "hypothetical_or_unknown");
  const smaller = compare("smaller", fourSlots.replace("max_dispatches: 4", "max_dispatches: 1"), "sequential");
  assert.equal(smaller.comparisons[4].recomputed.reason, "budget_exhausted");
  const moreApproval = compare("review", fourSlots.replace("approvals:\n", "approvals:\n  - {server: fixture, tool: write_file, action: write, resource: allowed.txt}\n"), "independent");
  assert.equal(moreApproval.comparisons[0].recomputed.verdict, "approval_required");
  const stricterClearance = compare("clearance", fourSlots.replace("public-drop: confidential", "public-drop: public"), "independent");
  assert.equal(stricterClearance.comparisons[4].recomputed.reason, "insufficient_clearance");

  const safePolicy = fourSlots.replace("public-drop: confidential", "public-drop: public");
  const invariant = { kind: "never_transfer", destination: "public-drop", from: "confidential" };
  const safePath = join(fixture.root, "safe.json");
  writeFileSync(safePath, JSON.stringify(scenario(safePolicy, invariant)));
  const safe = checked(fixture, ["verify", "check", "--scenario", safePath, "--json"]);
  assert.match(safe.status, /^(no_counterexample_within_bounds|exhaustive_for_declared_finite_model)$/);
  assert.ok(safe.explored_states > 10 && safe.explored_transitions > 30);
  for (const flag of ["--max-states", "--max-transitions"]) {
    const limited = checked(fixture, ["verify", "check", "--scenario", safePath, flag, "1", "--json"], 4);
    assert.equal(limited.status, "inconclusive_resource_limit");
  }
  const insecurePath = join(fixture.root, "insecure.json");
  const counterexample = join(fixture.root, "counterexample.json");
  writeFileSync(insecurePath, JSON.stringify(scenario(fourSlots, invariant)));
  const check = ["verify", "check", "--scenario", insecurePath, "--json"];
  const insecure = checked(fixture, [...check, "--out", counterexample], 5);
  const repeated = checked(fixture, check, 5);
  assert.deepEqual(insecure.counterexample, repeated.counterexample);
  assert.deepEqual(insecure.counterexample.trace.steps.map(({ transition }) => transition), [{ submit: 0 }, { submit: 3 }]);
  const reproduced = checked(fixture, ["verify", "reproduce", "--counterexample", counterexample, "--json"]);
  assert.equal(reproduced.identity, insecure.counterexample.identity);
  const missingApproval = join(fixture.root, "missing-approval.json");
  writeFileSync(missingApproval, JSON.stringify(scenario(fourSlots, { kind: "always_require_approval", tool: "write_file" })));
  assert.equal(checked(fixture, ["verify", "check", "--scenario", missingApproval, "--json"], 5)
    .counterexample.trace.steps.length, 1);
  writeFileSync(missingApproval, JSON.stringify({ ...scenario(fourSlots, invariant), script: "unsupported" }));
  assert.equal(checked(fixture, ["verify", "scenario", "--scenario", missingApproval, "--json"], 3).status, "invalid_scenario");
  assert.equal(fixture.invocations().length, 4);
  t.diagnostic(`Verified ${anchored.receipt_count} receipts through ${anchored.head.sequence}; analysis left upstream count at 4. Safe model ${safe.explored_states} states / ${safe.explored_transitions} transitions. Counterexample depth 2 after ${insecure.explored_states} states / ${insecure.explored_transitions} transitions; first replay divergence receipt ${stricter.first_divergence}.`);
});

test("an evidence insert failure in the live gateway prevents upstream dispatch and rolls back accounting", { timeout: 25_000 }, async (t) => {
  const fixture = setup(t);
  const peer = await readyGateway(t, fixture);
  const database = new DatabaseSync(join(fixture.root, "security", "writwell.sqlite"));
  try {
    database.exec(`CREATE TRIGGER injected_receipt_failure BEFORE INSERT ON evidence_receipts
      BEGIN SELECT RAISE(ABORT,'isolated test failure'); END`);
    peer.send(request("blocked", "tools/call", { name: "write_note",
      arguments: { path: "allowed.txt", value: "never dispatched" } }));
    assert.equal((await peer.next()).error.code, -32032);
    assert.equal(fixture.invocations().length, 0);
    assert.equal(checkedOperator(fixture, ["status"]).consumed, 0);
    assert.equal(fixture.exists("allowed.txt"), false);
    database.exec("DROP TRIGGER injected_receipt_failure");
  } finally {
    database.close();
  }
  peer.child.stdin.end();
  assert.deepEqual(await peer.exited, [0, null]);
  const after = checked(fixture, ["evidence", "export", "--config", fixture.configPath, "--out", join(fixture.root, "evidence.json")]);
  assert.equal(after.head.sequence, 2);
});
