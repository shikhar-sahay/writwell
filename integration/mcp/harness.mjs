import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath } from "node:url";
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
  return spawnSync(fixture.binary ?? binary, args, { encoding: "utf8", timeout: 12_000, cwd: fixture.root, ...options });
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
    finally { await rm(root, { recursive: true, force: true, maxRetries: 8, retryDelay: 100 }); }
  });
  const config = JSON.parse(readFileSync(template, "utf8"));
  // The independent SDK's cold catalog RPC shares the request deadline.
  if (edits.reference) config.limits.request_ms = 6_000;
  if (edits.catalogMs) config.limits.request_ms = edits.catalogMs;
  if (edits.startupMs) config.limits.startup_ms = edits.startupMs;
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
      if (!existsSync(log)) return [];
      const recorded = readFileSync(log, "utf8");
      const end = recorded.lastIndexOf("\n");
      // A polling read can observe an append before the writer has completed the record.
      return end < 0 ? [] : recorded.slice(0, end).split("\n").map(JSON.parse);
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
  let shutdown;
  const close = () => shutdown ??= (async () => {
    const pid = transport.pid;
    await client.close();
    if (pid !== null) {
      await waitFor(() => {
        try { process.kill(pid, 0); }
        catch (error) {
          if (error.code === "ESRCH") return true;
          throw error;
        }
        return false;
      }, 8_000, "gateway process did not exit after SDK close");
    }
  })();
  fixture.cleanup.push(close);
  try {
    await client.connect(transport, { timeout: 10_000 });
    // A pinned SDK connection can return before discovery and operator startup finish.
    await client.listTools({}, { timeout: fixture.config.limits.startup_ms + 2_000 });
  } catch (error) {
    await close();
    throw error;
  }
  return { client, close, diagnostics: () => stderr };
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
  const executable = checkpoint ? harness : (fixture.binary ?? binary);
  const args = checkpoint
    ? [fixture.configPath, checkpoint, join(fixture.root, "checkpoint")]
    : ["gateway", "serve", "--config", fixture.configPath, ...(fixture.deployment ? ["--deployment", fixture.deployment] : [])];
  const child = spawn(executable, args, {
    cwd: fixture.root, stdio: ["pipe", "pipe", "pipe"],
  });
  child.stdin.on("error", () => {});
  let stderr = "";
  child.stderr.on("data", (chunk) => { stderr += chunk; });
  const exited = once(child, "exit");
  const closed = once(child, "close");
  fixture.cleanup.push(async () => {
    child.stdin.end();
    if (!(await Promise.race([exited.then(() => true), delay(2_500, false, { ref: false })]))) child.kill();
    await exited;
    await closed;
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

async function waitFor(check, timeout = 2_000, message = "timed out waiting for observed event") {
  const deadline = performance.now() + timeout;
  while (performance.now() < deadline) {
    if (check()) return;
    await delay(10);
  }
  assert.ok(check(), message);
}

async function waitForHttpEndpoint(peer, timeout) {
  let endpoint;
  await waitFor(() => {
    endpoint = /^writwell MCP HTTP listening on (http:\/\/127\.0\.0\.1:\d+\/mcp)\r?\n/m.exec(peer.diagnostics())?.[1];
    return endpoint;
  }, timeout, "timed out waiting for the complete MCP HTTP listener announcement");
  return endpoint;
}

export { waitForHttpEndpoint, binary, contract, entry, revision, cli, command, connect, initialize, operator, raw, request, setup, tool, waitFor };
