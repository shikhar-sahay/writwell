import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, realpathSync, statSync, writeFileSync } from "node:fs";
import { arch, cpus, platform, release } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { cli, operator, raw, request, revision, waitForHttpEndpoint } from "./harness.mjs";
import { checked, enroll } from "./management.mjs";
import { contextFixture } from "./contexts.mjs";
import { remote, tlsMaterial } from "./http-fixture.mjs";

const [output, count = "9"] = process.argv.slice(2);
const rounds = Number(count);
const commit = process.env.WRITWELL_BENCHMARK_SOURCE;
assert.ok(output && Number.isInteger(rounds) && rounds >= 1 && rounds <= 10);
assert.match(commit ?? "", /^[a-f0-9]{40}$/);
const binary = realpathSync(process.env.WRITWELL_BINARY);
const modes = [
  ["stdio-to-stdio", "stdio", "write_note", "allowed.txt"],
  ["stdio-to-https-json", "stdio", "mirror_note", "mirrored.txt"],
  ["http-to-stdio", "http", "write_note", "allowed.txt"],
  ["http-to-https-json", "http", "mirror_note", "mirrored.txt"],
  ["stdio-to-http-sse", "stdio", "remote_note", "remote.txt"],
  ["http-to-http-sse", "http", "remote_note", "remote.txt"],
];
const warmup = 2;
const samplesPerRound = 12;
const alphabet = "abcdefghijklmnopqrstuvwxyz";
const samplePath = index => "sample-" + alphabet[Math.floor(index / 26)] + alphabet[index % 26] + ".txt";
const report = {
  format: "writwell.m11-operational-benchmark/v1",
  commit,
  binary_sha256: createHash("sha256").update(readFileSync(binary)).digest("hex"),
  environment: { os: platform(), architecture: arch(), release: release(), cpu: cpus()[0]?.model,
    logical_processors: cpus().length, node: process.version },
  profile: "Cargo release; SQLite WAL FULL; evidence signing enabled",
  methodology: "Isolated owner each round. Rotated pairing order. Two initial discarded calls per pairing. HTTP egress opens a fresh connection each call. Timings include protocol, policy, signed commits and fixture effect.",
  warmup, samplesPerRound, requestedRounds: rounds, rounds: [],
};

function processUse(pid) {
  if (platform() !== "win32") return null;
  const result = spawnSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command",
    "$p = Get-Process -Id " + pid + " -ErrorAction Stop; @($p.WorkingSet64,$p.TotalProcessorTime.TotalMilliseconds) | ConvertTo-Json -Compress"],
    { encoding: "utf8", timeout: 4_000, windowsHide: true });
  if (result.status !== 0) return null;
  const [working_set_bytes, cpu_milliseconds] = JSON.parse(result.stdout);
  return {working_set_bytes, cpu_milliseconds};
}

function size(path) {
  return existsSync(path) ? statSync(path).size : 0;
}

async function timed(action) {
  const started = performance.now();
  const value = await action();
  return [value, performance.now() - started];
}

for (let round = 0; round < rounds; round++) {
  test("optimized operational round " + (round + 1), {timeout: 120_000}, async t => {
    const {fixture} = contextFixture(t);
    fixture.binary = binary;
    const local = name => join(fixture.root, name);
    const config = fixture.config;
    const tls = tlsMaterial(fixture, "measure");
    const env = "WRITWELL_UPSTREAM_BENCHMARK_TLS";
    process.env[env] = tls.token;
    t.after(() => {delete process.env[env];});
    const json = await remote(fixture, "bench-json", "json", tls);
    const sse = await remote(fixture, "bench-sse", "sse");
    config.context_budget = 90;
    config.mcp_http = "127.0.0.1:0";
    config.upstreams = config.upstreams.filter(server => server.id !== "mirror");
    config.upstreams.push(
      {id:"mirror", transport:"streamable_http", endpoint:json.endpoint, address:"127.0.0.1",
        tls_ca_pem:tls.ca, credential:{environment:env, revision:1}},
      {id:"remote", transport:"streamable_http", endpoint:sse.endpoint, address:"127.0.0.1",
        allow_loopback_cleartext:true},
    );
    const binding = config.bindings.find(row => row.name === "mirror_note");
    binding.flow = {kind:"transfer", classification:"public", destination:"public-drop"};
    config.bindings.push({...binding, name:"remote_note", server:"remote"});
    const policyFile = local("contract.yaml");
    const paths = Array.from({length:2 * (warmup + samplesPerRound)}, (_, index) => samplePath(index));
    const localRules = paths.map(path => "  - {server: fixture, tool: write_file, action: write, resource: " + path + "}");
    const policy = readFileSync(policyFile, "utf8").replace("max_dispatches: 6", "max_dispatches: 90")
      .replace("permissions:" + String.fromCharCode(10), "permissions:" + String.fromCharCode(10)
        + [...localRules, "  - {server: remote, tool: write_file, action: write, resource: remote.txt}"]
          .join(String.fromCharCode(10)) + String.fromCharCode(10));
    writeFileSync(policyFile, policy);
    // Keep bounded event capture enabled for the fixture's readiness announcement.
    config.logging = "outcomes";
    fixture.write();
    const inspection = cli(fixture, "inspect");
    assert.equal(inspection.status, 0, inspection.stderr);
    for (const pin of config.bindings.filter(row => row.server === "mirror" || row.server === "remote")) {
      pin.fingerprint = JSON.parse(inspection.stdout).tools.find(row => row.server === pin.server && row.tool === "write_file").fingerprint;
    }
    fixture.write();
    const peer = raw(t, fixture);
    const [endpoint, readyMs] = await timed(() => waitForHttpEndpoint(peer, 40_000));
    const {digest} = enroll(fixture, ["fixture","vault","mirror","remote"]);
    const credential = local("benchmark.credential");
    const expires = String(Math.floor(Date.now() / 1000) + 480);
    const created = operator(fixture, ["contexts","create-session","benchmark",digest,"90",expires,"0",credential]);
    assert.equal(created.status, 0, created.stderr);
    const plan = local("activate.json");
    writeFileSync(plan, JSON.stringify({action:"set_session",id:"benchmark",status:"active"}));
    const activated = operator(fixture, ["contexts","apply","1",plan,"--confirm"]);
    assert.equal(activated.status, 0, activated.stderr);
    const secret = readFileSync(credential).toString("hex");
    const initial = processUse(peer.child.pid);
    const beforeDb = size(local(config.security.database)) + size(local(config.security.database + "-wal"));
    let seq = 0;
    let localSample = 0;
    const results = {};
    for (const [name, ingress, tool, nominalPath] of [...modes.slice(round % modes.length), ...modes.slice(0,round % modes.length)]) {
      const observations = [];
      for (let i = 0; i < warmup + samplesPerRound; i++) {
        const path = tool === "write_note" ? paths[localSample++] : nominalPath;
        const packet = request(++seq, "tools/call", {name:tool, arguments:{path,value:"synthetic sample " + seq}});
        const [response, ms] = await timed(async () => {
          if (ingress === "stdio") {
            packet.params._meta["io.writwell/contextCredential"] = secret;
            peer.send(packet);
            return peer.next();
          }
          const reply = await fetch(endpoint, {method:"POST",redirect:"error", body:JSON.stringify(packet),
            headers:{authorization:"Bearer " + secret,accept:"application/json, text/event-stream",
              "content-type":"application/json","mcp-method":"tools/call","mcp-name":tool,"mcp-protocol-version":revision},
            signal:AbortSignal.timeout(12_000)});
          assert.equal(reply.status,200);
          return reply.json();
        });
        assert.equal(response.result?.structuredContent?.written, path, JSON.stringify(response));
        if (i >= warmup) observations.push(ms);
      }
      results[name] = observations;
    }
    const later = processUse(peer.child.pid);
    const afterDb = size(local(config.security.database)) + size(local(config.security.database + "-wal"));
    const [plain, tlsCount, sseCount] = [fixture.invocations().length, json.count(), sse.count()];
    const expected = 2 * (warmup + samplesPerRound);
    assert.deepEqual([plain,tlsCount,sseCount], [expected,expected,expected]);
    peer.child.stdin.end();
    assert.deepEqual(await peer.exited,[0,null]);
    await assert.rejects(fetch(endpoint.replace("/mcp","/healthz"), {signal:AbortSignal.timeout(3_000)}));
    for (const [action,name] of [["key","key.json"],["checkpoint","checkpoint.json"],["export","bundle.json"]]) {
      checked(fixture, ["evidence",action,"--config",fixture.configPath,"--out",local(name)]);
    }
    const evidence = ["--bundle",local("bundle.json"),"--trusted-key",local("key.json"),"--checkpoint",local("checkpoint.json"),"--json"];
    const [verification, verifyMs] = await timed(() => checked(fixture, ["evidence","verify",...evidence]));
    const [replay, replayMs] = await timed(() => checked(fixture, ["replay","baseline",...evidence,"--contract",policyFile]));
    assert.equal(verification.coverage,"valid_checkpoint_anchored");
    assert.equal(replay.status,"matched");
    assert.equal(replay.contexts.final_owner_usage,seq);
    assert.deepEqual([fixture.invocations().length,json.count(),sse.count()], [plain,tlsCount,sseCount]);
    report.rounds.push({round: round + 1, gateway_ready_ms:readyMs, verify_ms:verifyMs, replay_ms:replayMs,
      memory_cpu_before:initial, memory_cpu_after:later, sqlite_wal_before_bytes:beforeDb,
      sqlite_wal_after_bytes:afterDb, evidence_bytes:size(local("bundle.json")), receipts:verification.receipt_count,
      independent_effects:[plain,tlsCount,sseCount], listener_released:true, results});
  });
}

test.after(() => {
  const summarize = values => {
    const ordered = values.toSorted((left,right) => left-right);
    const middle = (ordered.length-1)/2;
    return {samples:ordered.length, median_ms:(ordered[Math.floor(middle)]+ordered[Math.ceil(middle)])/2,
      p95_ms:ordered[Math.ceil(0.95*ordered.length)-1], max_ms:ordered.at(-1)};
  };
  report.statistics = Object.fromEntries(modes.map(([name]) => [name, {
    ...(report.rounds.length ? summarize(report.rounds.flatMap(row => row.results[name])) : {samples:0}),
    round_medians_ms:report.rounds.map(row => summarize(row.results[name]).median_ms),
  }]));
  report.completedRounds = report.rounds.length;
  writeFileSync(output, JSON.stringify(report,null,2)+String.fromCharCode(10), {flag:"wx"});
});
