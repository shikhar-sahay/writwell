import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { realpathSync, writeFileSync } from "node:fs";
import { arch, platform, release } from "node:os";
import { fileURLToPath } from "node:url";

const [count, output] = process.argv.slice(2);
const runs = Number(count);
assert.ok(Number.isInteger(runs) && runs >= 3 && runs <= 10 && output,
  "usage: node integration/mcp/http-campaign.mjs <3..10 runs> <new JSON path>");
const executable = realpathSync(process.env.WRITWELL_BINARY);
const testFile = fileURLToPath(new URL("./http.test.mjs", import.meta.url));
const samples = [];
const campaignStarted = performance.now();
for (let i = 0; i < runs; i++) {
  const started = performance.now();
  const result = spawnSync(process.execPath, ["--test", "--test-reporter=tap", testFile], {
    env: { ...process.env, WRITWELL_BINARY: executable },
    encoding: "utf8",
    timeout: 140_000,
    maxBuffer: 128 * 1024,
  });
  if (result.status !== 0) throw new Error("mixed-transport evaluation failed at run " + (i + 1) + "\n" + result.stdout + result.stderr);
  const row = result.stdout.split(/\r?\n/).find(line => line.startsWith("# M10 "));
  assert.ok(row, "expected observed synthetic acceptance data");
  const sample = JSON.parse(row.slice("# M10 ".length));
  assert.deepEqual(sample.beforeOffline, sample.afterOffline);
  assert.equal(sample.matrix.length, 4);
  assert.equal(sample.releasedListener, true);
  const maintenance = result.stdout.split(/\r?\n/).find(line => line.startsWith("# M11 "));
  assert.ok(maintenance, "expected observed HTTPS maintenance data");
  samples.push({...sample, maintenance:JSON.parse(maintenance.slice("# M11 ".length)),
    duration_ms:performance.now()-started});
}
const statistics = {};
for (const key of Object.keys(samples[0].timingsMs)) {
  const values = samples.map(row => row.timingsMs[key]).sort((a,b) => a-b);
  assert.ok(values.every(value => Number.isFinite(value) && value >= 0));
  const center = (values.length - 1) / 2;
  statistics[key] = {
    samples: values.length,
    median: (values[Math.floor(center)] + values[Math.ceil(center)]) / 2,
    p95: values[Math.ceil(values.length * 0.95) - 1],
  };
}
const report = {
  format: "writwell.m11-reliability-campaign/v1",
  environment: { os: platform(), architecture: arch(), kernel: release(), node: process.version },
  build: process.env.WRITWELL_BENCHMARK_SOURCE ?? "unrecorded",
  completed: samples.length, duration_ms:performance.now()-campaignStarted, statistics, samples,
};
writeFileSync(output, JSON.stringify(report, null, 2) + "\n", { flag: "wx" });
console.log(JSON.stringify({ completed: report.completed, statistics }, null, 2));
