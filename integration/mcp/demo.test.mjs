import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import {
  existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { test } from "node:test";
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
const contract = readFileSync(new URL("fixtures/contract.yaml", import.meta.url), "utf8");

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
  const db = command(fixture, ["storage", "init", "--config", fixture.configPath]);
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
    root, config, configPath, cleanup,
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
