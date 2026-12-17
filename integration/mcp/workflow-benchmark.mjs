import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { arch, cpus, platform, release } from "node:os";
import { join } from "node:path";
import { performance } from "node:perf_hooks";
import { test } from "node:test";
import { binary, connect, tool } from "./harness.mjs";
import { checked, lifecycle, readConfidential, workflowFixture } from "./workflow.mjs";

const warmups = 5;
const samples = 24;
const count = warmups + samples;
const pathFor = (index) => `note-${String.fromCharCode(97 + Math.floor(index / 26))}${String.fromCharCode(97 + index % 26)}.txt`;

function summarize(raw) {
  assert.ok(raw.length >= samples);
  const ordered = raw.toSorted((left, right) => left - right);
  const middle = Math.floor(ordered.length / 2);
  return { milliseconds: raw,
    median_ms: ordered.length % 2 ? ordered[middle] : (ordered[middle - 1] + ordered[middle]) / 2,
    p95_ms: ordered[Math.ceil(ordered.length * 0.95) - 1] };
}

test("compare optimized legacy and workflow workloads", { timeout: 300_000 }, async (t) => {
  const source = process.env.WRITWELL_BENCH_COMMIT;
  const path = process.env.WRITWELL_BENCH_REPORT;
  assert.ok(source && path && process.env.WRITWELL_BINARY, "supply the release binary, source commit and new output path");
  assert.match(source, /^[a-f0-9]{40}$/);
  const result = {};
  for (const [enabled, round] of [[false, 1], [true, 1], [true, 2], [false, 2]]) {
    const { fixture, policy, counts } = workflowFixture(t);
    const extended = policy.replace("max_dispatches: 3", "max_dispatches: 64").replace("permissions:\n",
      "permissions:\n" + Array.from({ length: count }, (_, index) =>
        `  - {server: fixture, tool: write_file, action: write, resource: ${pathFor(index)}}\n`).join(""));
    writeFileSync(join(fixture.root, "contract.yaml"), extended);
    if (!enabled) delete fixture.config.workflow;
    fixture.write();
    const { client } = await connect(t, fixture);
    let revision = 0;
    if (enabled) {
      lifecycle(fixture, "create", revision++);
      lifecycle(fixture, "activate", revision++);
    }
    const durations = { signed_call: [], transfer_denial: [], signed_lifecycle: [], evidence_verify: [], baseline_replay: [] };
    async function record(category, index, run) {
      const start = performance.now();
      await run();
      if (index >= warmups) durations[category].push(performance.now() - start);
    }
    for (let index = 0; index < count; index++) {
      await record("signed_call", index, async () => {
        const operation = await tool(client, "write_note", pathFor(index), "synthetic controlled benchmark");
        assert.equal(operation.structuredContent.written, pathFor(index));
      });
    }
    assert.ok((await readConfidential(client)).structuredContent.note);
    for (let index = 0; index < count; index++) {
      await record("transfer_denial", index, () => assert.rejects(
        tool(client, "export_note", "export.txt", `denied sample ${index}`), (error) => error.code === -32030));
      if (enabled) await record("signed_lifecycle", index, () => {
        assert.equal(lifecycle(fixture, "pause", revision++).status, "paused");
        assert.equal(lifecycle(fixture, "resume", revision++).status, "active");
      });
    }
    assert.deepEqual(counts(), [1, count]);
    await client.close();
    const local = (name) => join(fixture.root, name);
    for (const [action, output] of [["key", "public.json"], ["export", "bundle.json"], ["checkpoint", "anchor.json"]]) {
      checked(fixture, ["evidence", action, "--config", fixture.configPath, "--out", local(output)]);
    }
    const options = ["--bundle", local("bundle.json"), "--trusted-key", local("public.json"), "--checkpoint", local("anchor.json"), "--json"];
    for (let index = 0; index < count; index++) {
      await record("evidence_verify", index, () => assert.equal(checked(fixture, ["evidence", "verify", ...options]).coverage, "valid_checkpoint_anchored"));
      await record("baseline_replay", index, () => assert.equal(
        checked(fixture, ["replay", "baseline", ...options, "--contract", local("contract.yaml")]).status, "matched"));
    }
    assert.deepEqual(counts(), [1, count]);
    result[`${enabled ? "workflow" : "standalone"}_round_${round}`] = Object.fromEntries(
      Object.entries(durations).filter(([, values]) => values.length).map(([name, values]) => [name, summarize(values)]));
  }
  const report = {
    source, binary_sha256: createHash("sha256").update(readFileSync(binary)).digest("hex"),
    host: { platform: platform(), release: release(), architecture: arch(), cpu: cpus()[0].model, node: process.version },
    warmups_per_round: warmups, samples_per_round: samples,
    boundaries: {
      signed_call: "Real MCP round trip including signed authorization, attempt and outcome, WAL FULL",
      transfer_denial: "MCP round trip after trusted confidential read, including signed denial",
      signed_lifecycle: "Authenticated pause and resume pair including two CLI process launches",
      evidence_verify: "CLI process and anchored offline verification",
      baseline_replay: "CLI process, anchored verification and offline baseline replay",
    },
    result,
  };
  writeFileSync(path, JSON.stringify(report, null, 2) + "\n", { flag: "wx" });
  t.diagnostic(JSON.stringify(Object.fromEntries(Object.entries(result).map(([name, categories]) =>
    [name, Object.fromEntries(Object.entries(categories).map(([category, { median_ms, p95_ms }]) => [category, [median_ms, p95_ms]]))]))));
});
