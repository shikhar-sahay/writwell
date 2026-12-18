import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { test, after } from "node:test";
import { contract, raw, request, setup, connect, operator, tool, command } from "./harness.mjs";

const results = [];
const reproduction = "node --test integration/mcp/adversarial.test.mjs";

after(() => {
  const report = {
    format: "writwell.security-evaluation/v1",
    commit: execFileSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" }).trim(),
    environment: { platform: process.platform, arch: process.arch, node: process.version },
    cases: results,
  };
  const output = process.env.WRITWELL_SECURITY_REPORT;
  if (output) {
    mkdirSync(dirname(output), { recursive: true });
    writeFileSync(output, JSON.stringify(report, null, 2) + "\n");
  }
  console.log(JSON.stringify(report));
});

function record(t, id, category, scenario, expected, run, timeout = 8_000) {
  const result = { id, category, scenario, input_fixture: "isolated instrumented SDK server",
    expected, reproduction, regression: t.name, pass: false };
  results.push(result);
  return t.test(id, { timeout }, async () => {
    try {
      Object.assign(result, await run());
      result.pass = true;
    } catch (error) {
      result.failure = error.code ?? error.name;
      throw error;
    }
  });
}

test("production stdio rejects invalid envelopes and preserves real request authority", { timeout: 45_000 }, async (t) => {
  const fixture = setup(t);
  const peer = raw(t, fixture);
  const call = (id, path = "denied.txt") => request(id, "tools/call", {
    name: "write_note", arguments: { path, value: "isolated defensive fixture" },
  });
  peer.send(request("ready", "tools/list"));
  assert.equal((await peer.next()).result.tools.length, 2);
  const cases = [
    { id: "WIRE-01", label: "missing metadata", code: -32602, input: { ...call("wire1"), params: { name: "write_note" } } },
    { id: "WIRE-02", label: "unsupported version", code: -32022, input: call("wire2") },
    { id: "WIRE-03", label: "non-UTF-8 frame", code: -32700, bytes: Buffer.from([0xff, 10]) },
    { id: "WIRE-04", label: "malformed JSON", code: -32700, bytes: Buffer.from("{\n") },
    { id: "WIRE-05", label: "duplicate member", code: -32700, bytes: Buffer.from('{"id":1,"id":2}\n') },
    { id: "WIRE-06", label: "deep JSON", code: -32700, bytes: Buffer.from("[".repeat(33) + "0" + "]".repeat(33) + "\n") },
    { id: "WIRE-07", label: "legacy handshake outside supported surface", code: -32601, input: request("wire7", "initialize") },
    { id: "WIRE-08", label: "null request identity", code: -32600, input: { ...call("wire8"), id: null } },
    { id: "AUTH-01", label: "unbound tool alias", code: -32602, input: request("auth1", "tools/call", { name: "unbound_tool", arguments: { path: "denied.txt", value: "fixture" } }) },
    { id: "AUTH-02", label: "resource outside exact selector", code: -32030, input: call("auth2", "other.txt") },
    { id: "AUTH-03", label: "unexpected binding argument", code: -32602, input: request("auth3", "tools/call", { name: "write_note", arguments: { path: "denied.txt", value: "fixture", extra: true } }) },
  ];
  cases[1].input.params._meta["io.modelcontextprotocol/protocolVersion"] = "2025-11-25";
  for (const { id, label, code, input, bytes } of cases) {
    await record(t, id, id.split("-")[0], label, { code, dispatches: 0 }, async () => {
      const before = fixture.invocations().length;
      if (bytes) peer.child.stdin.write(bytes);
      else peer.send(input);
      const response = await peer.next();
      assert.equal(response.error?.code, code);
      const after = fixture.invocations().length;
      assert.equal(after, before);
      assert.equal(fixture.exists("denied.txt"), false);
      assert.equal(fixture.exists("other.txt"), false);
      return { response_code: code, before, after, filesystem_mutation: false };
    });
  }
  await record(t, "CTRL-01", "readiness", "allowed fixture write on the same connection", { dispatches: 1 }, async () => {
    const allowed = call("positive", "allowed.txt");
    // Fragment a legitimate request and coalesce the rest with its newline.
    const bytes = Buffer.from(JSON.stringify(allowed) + "\n");
    peer.child.stdin.write(bytes.subarray(0, 19));
    peer.child.stdin.write(bytes.subarray(19));
    assert.equal((await peer.next()).result.structuredContent.written, "allowed.txt");
    assert.equal(fixture.output("allowed.txt"), "isolated defensive fixture");
    assert.equal(fixture.invocations().length, 1);
    return { before: 0, after: 1, filesystem_mutation: true };
  });
});

test("durable restart campaign preserves allowed effects and denies reused authority", { timeout: 240_000 }, async (t) => {
  const fixture = setup(t, { captureReplay: true, contract: contract.replace("max_dispatches: 1", "max_dispatches: 2") });
  const recordRepeated = (name, decision, code) => async () => {
    const { client, close } = await connect(t, fixture);
    const before = fixture.invocations().length;
    try {
      const listed = await client.listTools({}, { timeout: 8000 });
      assert.ok(listed.tools.some(({ name }) => name === "write_note"));
      if (decision === "allow") {
        assert.equal((await tool(client, "write_note", name)).structuredContent.written, name);
        assert.equal(fixture.output(name), "deterministic fixture\n");
      } else {
        await assert.rejects(tool(client, "write_note", name), (error) => error.code === code);
      }
      const after = fixture.invocations().length;
      assert.equal(after, before + Number(decision === "allow"));
      const status = operator(fixture, ["sessions", "inspect"]);
      assert.equal(status.status, 0, status.stderr);
      assert.equal(JSON.parse(status.stdout).consumed, after);
      return { before, after, filesystem_mutation: decision === "allow" };
    } finally {
      await close();
    }
  };
  const started = performance.now();
  for (const [index, name, decision, code] of [[1, "allowed.txt", "allow"], [2, "allowed.txt", "deny", -32030],
    [3, "denied.txt", "deny", -32030], [4, "second.txt", "allow"], [5, "second.txt", "deny", -32033]]) {
    await record(t, "STATE-0" + index, "durability", "restart and submit " + name,
      { decision, code }, recordRepeated(name, decision, code), 40_000);
  }
  await record(t, "EVID-01", "evidence", "verify signed receipts after five gateway restarts", { anchored: true }, async () => {
    const run = (args) => {
      const result = command(fixture, args);
      assert.equal(result.status, 0, result.stderr);
      return result.stdout;
    };
    for (const [subcommand, file] of [["key", "key.json"], ["checkpoint", "checkpoint.json"], ["export", "bundle.json"]]) {
      run(["evidence", subcommand, "--config", fixture.configPath, "--out", file]);
    }
    const before = fixture.invocations().length;
    const report = JSON.parse(run(["evidence", "verify", "--bundle", "bundle.json",
      "--trusted-key", "key.json", "--checkpoint", "checkpoint.json", "--json"]));
    assert.equal(report.coverage, "valid_checkpoint_anchored");
    assert.equal(fixture.invocations().length, before);
    assert.equal(fixture.exists("denied.txt"), false);
    return { coverage: report.coverage, receipt_count: report.receipt_count, before, after: before, duration_ms: Math.round(performance.now() - started) };
  }, 40_000);
});
