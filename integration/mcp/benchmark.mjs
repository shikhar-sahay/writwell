import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { mkdirSync, readFileSync, statfsSync, writeFileSync } from "node:fs";
import { arch, cpus, platform, release, totalmem } from "node:os";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";
import { Client } from "@modelcontextprotocol/client";
import { StdioClientTransport } from "@modelcontextprotocol/client/stdio";
import { binary, command, connect, contract, entry, operator, raw, request, revision, setup, tool, waitFor } from "./harness.mjs";

const samples = Number(process.env.WRITWELL_BENCH_SAMPLES ?? 40);
const rounds = Number(process.env.WRITWELL_BENCH_ROUNDS ?? 2);
const warmup = 5;
const overlapRequestMs = 4_000;
const payload = "repeatable synthetic file payload";
assert(Number.isSafeInteger(samples) && samples >= 4 && samples <= 100);
assert(Number.isSafeInteger(rounds) && rounds >= 1 && rounds <= 4);
assert(process.env.WRITWELL_BINARY, "set WRITWELL_BINARY to the optimized candidate executable");

function label(index) {
  return "request-" + String.fromCharCode(97 + Math.floor(index / 26), 97 + (index % 26)) + ".txt";
}

function policy(count, extra) {
  const permissions = Array.from({ length: count + extra }, (_, i) =>
    "  - {server: fixture, tool: write_file, action: write, resource: " + label(i) + "}\n");
  return contract.replace("permissions:\n", "permissions:\n" + permissions.join(""))
    .replace("max_dispatches: 1", "max_dispatches: " + (count + 3));
}

export function statistics(values) {
  const ordered = [...values].sort((left, right) => left - right);
  const count = values.length;
  if (!count) throw new Error("empty timing sample");
  const mean = values.reduce((sum, value) => sum + value, 0) / count;
  const nearest = (fraction) => ordered[Math.ceil(count * fraction) - 1];
  return { count, min_ms: ordered[0], median_ms: nearest(0.5), p95_ms: nearest(0.95),
    p99_ms: count >= 100 ? nearest(0.99) : null, mean_ms: mean,
    dispersion_ms: Math.sqrt(values.reduce((sum, value) => sum + (value - mean) ** 2, 0) / count),
    max_ms: ordered.at(-1), sequential_ops_s: 1000 / mean };
}

function record(values, elapsed) {
  values.push(Number(elapsed.toFixed(5)));
}

async function series(size, measure) {
  const durations = [];
  for (let index = 0; index < size; index++) {
    const start = performance.now();
    await measure(index);
    record(durations, performance.now() - start);
  }
  return { samples_ms: durations, ...statistics(durations) };
}

function checked(fixture, arguments_, code = 0) {
  const result = command(fixture, arguments_);
  assert.equal(result.status, code, result.stderr);
  return result.stdout;
}

async function direct(fixture) {
  const client = new Client({ name: "writwell-benchmark", version: "1" }, {
    versionNegotiation: { mode: { pin: revision } },
  });
  const transport = new StdioClientTransport({
    command: process.execPath, args: [entry, "normal"], cwd: fixture.root, stderr: "pipe",
  });
  transport.stderr.resume();
  fixture.cleanup.push(() => client.close());
  await client.connect(transport, { timeout: 10_000 });
  await client.listTools({}, { timeout: 10_000 });
  return client;
}

async function checkedWrite(client, fixture, toolName, index) {
  const name = label(index);
  const value = payload;
  const result = await tool(client, toolName, name, value);
  assert.equal(result.structuredContent.written, name);
  assert.equal(fixture.output(name), value);
}

async function apiMeasurements(fixture) {
  const assets = fileURLToPath(new URL("../../frontend/dist", import.meta.url));
  const child = spawn(binary, ["workstation", "serve", "--config", fixture.configPath,
    "--assets", assets, "--port", "0"], { cwd: fixture.root, stdio: ["ignore", "pipe", "ignore"] });
  const exited = once(child, "exit");
  fixture.cleanup.push(async () => { child.kill(); await exited; });
  let output = "";
  child.stdout.setEncoding("utf8").on("data", (chunk) => { output += chunk; });
  await waitFor(() => /One-use workstation code .* [\da-f]{64}/.test(output) || child.exitCode !== null);
  const origin = output.match(/^Workstation (http:\/\/127\.0\.0\.1:\d+)$/m)?.[1];
  const code = output.match(/^One-use workstation code .* ([\da-f]{64})$/m)?.[1];
  assert(origin && code, "workstation ready");
  const login = await fetch(origin + "/api/v1/auth/bootstrap", {
    method: "POST", headers: { "Content-Type": "application/json", Origin: origin },
    body: JSON.stringify({ code }), signal: AbortSignal.timeout(5000),
  });
  assert.equal(login.status, 200);
  const cookie = login.headers.get("set-cookie").split(";")[0];
  const headers = { Cookie: cookie };
  const auth = await login.json();
  const one = (route) => fetch(origin + "/api/v1" + route, { headers, signal: AbortSignal.timeout(5000) });
  const results = {};
  for (const [label, route] of [["sessions", "/sessions"], ["evidence", "/evidence/receipts"]]) {
    await (await one(route)).json();
    results[label] = await series(samples, async () => {
      const response = await one(route);
      assert.equal(response.status, 200);
      await response.json();
    });
  }
  results.stream = await series(Math.min(samples, 10), async () => {
    const response = await one("/events");
    assert.equal(response.status, 200);
    const reader = response.body.getReader();
    try {
      let received = "";
      while (!received.includes("\n\n")) {
        const { done, value } = await reader.read();
        assert.equal(done, false);
        received += Buffer.from(value).toString("utf8");
      }
      assert.match(received, /event: snapshot[\s\S]*"connection":"connected"/);
    } finally {
      await reader.cancel();
    }
  });
  assert.equal((await fetch(origin + "/api/v1/auth/logout", {
    method: "POST", headers: { ...headers, Origin: origin, "X-Writwell-CSRF": auth.csrf },
    signal: AbortSignal.timeout(5000),
  })).status, 204);
  child.kill();
  await exited;
  return results;
}

async function durable(fixture, count, options) {
  const ready = performance.now();
  const { client } = await connect(null, fixture);
  const startup_ms = performance.now() - ready;
  for (let i = 0; i < warmup; i++) await checkedWrite(client, fixture, "write_note", i);
  const write = await series(count - warmup, (i) => checkedWrite(client, fixture, "write_note", i + warmup));
  let denial = null;
  let approval = null;
  let api = null;
  if (options.extended) {
    denial = await series(Math.min(samples, 30), (i) => assert.rejects(
      tool(client, "write_note", "denied.txt", "synthetic denied " + i), (error) => error.code === -32030));
    assert.equal(fixture.invocations().length, count);
    assert.equal(fixture.exists("denied.txt"), false);
    const prepare = performance.now();
    let id;
    await assert.rejects(tool(client, "write_note", "approval.txt", "synthetic checked operation"), (error) => {
      id = error.data?.challenge;
      return error.code === -32031 && typeof id === "string";
    });
    const pending_ms = performance.now() - prepare;
    const review = performance.now();
    const approved = operator(fixture, ["approvals", "approve", id], { input: "APPROVE " + id + "\n" });
    assert.equal(approved.status, 0, approved.stderr);
    assert.equal(fixture.invocations().length, count);
    const review_cli_ms = performance.now() - review;
    const retry = performance.now();
    const result = await tool(client, "write_note", "approval.txt", "synthetic checked operation");
    assert.equal(result.structuredContent.written, "approval.txt");
    approval = { pending_ms, review_cli_ms, approved_resubmission_ms: performance.now() - retry };
    assert.equal(fixture.invocations().length, count + 1);
    api = await apiMeasurements(fixture);
  }
  await client.close();
  for (const [subcommand, path] of [["key", "key.json"], ["checkpoint", "checkpoint.json"], ["export", "bundle.json"]]) {
    checked(fixture, ["evidence", subcommand, "--config", fixture.configPath, "--out", path]);
  }
  const trust = ["--bundle", "bundle.json", "--trusted-key", "key.json", "--checkpoint", "checkpoint.json", "--json"];
  const before = fixture.invocations().length;
  const receipts = JSON.parse(fixture.output("bundle.json")).receipts.length;
  let trace = 0;
  const analyze = async (args, verify) => series(Math.min(samples, 8), () => {
    verify(JSON.parse(checked(fixture, args)));
  });
  const evidence = await analyze(["evidence", "verify", ...trust],
    (report) => { assert.equal(report.coverage, "valid_checkpoint_anchored"); assert.equal(report.receipt_count, receipts); });
  const baseline = await analyze(["replay", "baseline", ...trust, "--contract", "contract.yaml"],
    (report) => { assert.equal(report.status, "matched"); trace = report.comparisons.length; });
  writeFileSync(resolve(fixture.root, "alternative.yaml"), options.contract.replace("denials:\n",
    "denials:\n  - {server: fixture, tool: write_file, action: write, resource: " + label(0) + "}\n"));
  const counterfactual = await analyze(["replay", "compare", ...trust, "--contract", "alternative.yaml", "--mode", "sequential"],
    (report) => { assert.equal(report.status, "compared"); assert.equal(report.first_divergence, 3); });
  assert.equal(fixture.invocations().length, before);
  return { startup_ms, write, denial, approval, api, evidence, baseline, counterfactual, receipts, trace,
    upstream_before_analysis: before, upstream_after_analysis: fixture.invocations().length };
}

async function overlapAndTimeout(t) {
  const fixture = setup(t, {
    mode: "hang",
    // The same deadline covers the initial catalog RPC. Let discovery finish
    // on slower hosts before timing a fixture that intentionally never replies.
    change: (config) => { config.limits.request_ms = overlapRequestMs; },
  });
  const peer = raw(t, fixture);
  peer.send(request("discover", "tools/list"));
  assert.equal((await peer.next()).result.tools.length, 2);
  const call = (id, path) => request(id, "tools/call", {
    name: "write_note", arguments: { path, value: "isolated timeout workload" },
  });
  const started = performance.now();
  peer.send(call("in-flight", "allowed.txt"));
  await waitFor(() => fixture.invocations().length === 1);
  const contenders = 4;
  const overlap = performance.now();
  for (let i = 0; i < contenders; i++) peer.send(call("contender-" + i, "second.txt"));
  for (let i = 0; i < contenders; i++) {
    const reply = await peer.next();
    assert.equal(reply.id, "contender-" + i);
    assert.equal(reply.error.code, -32036);
  }
  const busy_batch_ms = performance.now() - overlap;
  const result = await peer.next();
  assert.equal(result.id, "in-flight");
  assert.equal(result.error.code, -32035);
  assert.equal(result.error.data.outcome, "execution_unknown");
  assert.equal(fixture.invocations().length, 1);
  assert.equal(fixture.exists("allowed.txt"), false);
  assert.equal(fixture.exists("second.txt"), false);
  const timeout_roundtrip_ms = performance.now() - started;
  peer.child.stdin.end();
  await peer.exited;
  return { contenders, busy_batch_ms, timeout_roundtrip_ms, invocations: 1 };
}

test("optimized release-shaped direct and mediated workloads", { timeout: 220_000 }, async (t) => {
  const count = samples + warmup;
  const report = {
    format: "writwell.performance/v1",
    commit: execFileSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" }).trim(),
    environment: { cpu: cpus()[0].model, logical_cpus: cpus().length, memory_bytes: totalmem(),
      os: platform(), os_release: release(), architecture: arch(), node: process.version,
      compiler: execFileSync("rustc", ["--version"], { encoding: "utf8" }).trim(),
      sdk: "2.4.0", profile: "release", durability: "wal_full" },
    configuration: { samples, rounds, warmup, extra_selectors: 70, max_in_flight: 1,
      input: "flat .txt write, create-new", payload_bytes: Buffer.byteLength(payload),
      overlap: "four contenders on one stdio session", overlap_request_ms: overlapRequestMs },
    rounds: [],
  };
  for (let round = 0; round < rounds; round++) {
    const result = {};
    const directRun = async () => {
      const upstream = setup(t);
      try { report.environment.temporary_filesystem_type = statfsSync(upstream.root).type; } catch { /* OS unavailable */ }
      const start = performance.now();
      const client = await direct(upstream);
      result.direct_startup_ms = performance.now() - start;
      for (let i = 0; i < warmup; i++) await checkedWrite(client, upstream, "write_file", i);
      result.direct = await series(samples, (i) => checkedWrite(client, upstream, "write_file", i + warmup));
      assert.equal(upstream.invocations().length, count);
      await client.close();
    };
    const mediatedRun = async () => {
      const source = policy(count, 0);
      result.mediated = await durable(setup(t, { contract: source, captureReplay: true }),
        count, { contract: source, extended: true });
    };
    if (round % 2 === 0) { await directRun(); await mediatedRun(); }
    else { await mediatedRun(); await directRun(); }
    const denseCount = Math.max(warmup + 4, Math.floor(count / 2));
    const dense = policy(denseCount, 70);
    result.dense = await durable(setup(t, { contract: dense, captureReplay: true }), denseCount, { contract: dense });
    const solver = setup(t);
    const file = fileURLToPath(new URL("../../verification/examples/sensitive-transfer.json", import.meta.url));
    let found;
    const before = solver.invocations().length;
    result.bounded = await series(Math.min(samples, 8), () => {
      found = JSON.parse(checked(solver, ["verify", "check", "--scenario", file, "--json"], 5));
      assert.equal(found.status, "counterexample_found");
    });
    result.bounded.states = found.explored_states;
    result.bounded.transitions = found.explored_transitions;
    assert.equal(solver.invocations().length, before);
    result.median_overhead_ms = result.mediated.write.median_ms - result.direct.median_ms;
    result.median_overhead_ratio = result.mediated.write.median_ms / result.direct.median_ms;
    result.overlap_timeout = await overlapAndTimeout(t);
    report.rounds.push(result);
  }
  const destination = resolve(process.env.WRITWELL_BENCH_REPORT ?? "target/m6/performance.json");
  mkdirSync(resolve(destination, ".."), { recursive: true });
  writeFileSync(destination, JSON.stringify(report, null, 2) + "\n");
  for (const [index, result] of report.rounds.entries()) {
    console.log(JSON.stringify({ round: index + 1, direct_ms: result.direct.median_ms,
      mediated_ms: result.mediated.write.median_ms, overhead_ms: result.median_overhead_ms,
      evidence_receipts: result.mediated.receipts, trace_evaluations: result.mediated.trace }));
  }
});
