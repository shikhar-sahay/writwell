import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { test } from "node:test";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { Client, StreamableHTTPClientTransport } from "@modelcontextprotocol/client";
import { cli, command, operator, raw, request, revision, waitForHttpEndpoint } from "./harness.mjs";
import { checked, enroll, manage } from "./management.mjs";
import { contextFixture } from "./contexts.mjs";
import { python, remote, tlsMaterial } from "./http-fixture.mjs";
const pythonFixture = fileURLToPath(new URL("./python_http.py", import.meta.url));


test("HTTP readiness waits for a complete listener announcement on stderr", async () => {
  const url = "http://127.0.0.1:49152/mcp";
  const prefix = "writwell MCP HTTP listening";
  const chunks = [prefix, " on " + url.slice(0, -2), url.slice(-2), "\r\n"];
  let stderr = "startup diagnostic\r\n";
  let read = 0;
  const peer = { diagnostics: () => stderr += chunks[read++] ?? "" };
  assert.equal(await waitForHttpEndpoint(peer, 2_000), url);
  assert.equal(read, chunks.length);
});

test("one owner mediates all four stdio and HTTP paths with durable response loss", { timeout: 120_000 }, async t => {
  const { fixture, allCounts } = contextFixture(t);
  const local = name => join(fixture.root, name);
  const tls = tlsMaterial(fixture);
  const tokenKey = "WRITWELL_UPSTREAM_TEST_HTTP";
  const prior = process.env[tokenKey];
  process.env[tokenKey] = tls.token;
  t.after(() => {
    if (prior === undefined) delete process.env[tokenKey];
    else process.env[tokenKey] = prior;
  });
  const first = await remote(fixture, "remote-json", "json", tls);
  const second = await remote(fixture, "remote-events", python ? "python" : "sse");
  fixture.config.context_budget = 8;
  fixture.config.mcp_http = "127.0.0.1:0";
  fixture.config.upstreams = fixture.config.upstreams.filter(server => server.id !== "mirror");
  const spec = [["mirror", first, "mirror_note"], ["remote", second, "remote_note"]];
  for (const [id, fixtureServer, name] of spec) {
    fixture.config.upstreams.push({
      id, transport: "streamable_http", endpoint: fixtureServer.endpoint,
      address: "127.0.0.1",
      ...(fixtureServer === first ? {
        tls_ca_pem: tls.ca, credential: { environment: tokenKey, revision: 1 },
      } : { allow_loopback_cleartext: true }),
    });
    if (id !== "mirror") fixture.config.bindings.push({ ...fixture.config.bindings.find(row => row.name === "mirror_note"), name, server: id });
    const row = fixture.config.bindings.find(row => row.name === name);
    row.flow = { kind: "transfer", classification: "public", destination: "public-drop" };
  }
  const policy = readFileSync(local("contract.yaml"), "utf8").replace("permissions:\n",
    "permissions:\n  - {server: remote, tool: write_file, action: write, resource: remote.txt}\n");
  writeFileSync(local("contract.yaml"), policy);
  const tlsServer = fixture.config.upstreams.find(server => server.id === "mirror");
  tlsServer.endpoint = first.endpoint.replace("m10.test", "different.test");
  fixture.write();
  const invalidIdentity = cli(fixture, "inspect");
  assert.equal(invalidIdentity.status, 1, invalidIdentity.stderr);
  assert.match(invalidIdentity.stderr, /TlsTrust/);
  assert.equal(first.count(), 0);
  tlsServer.endpoint = first.endpoint;
  delete tlsServer.tls_ca_pem;
  fixture.write();
  const untrusted = cli(fixture, "inspect");
  assert.equal(untrusted.status, 1, untrusted.stderr);
  assert.match(untrusted.stderr, /TlsTrust/);
  tlsServer.tls_ca_pem = tls.ca;
  fixture.write();
  const inspection = cli(fixture, "inspect");
  assert.equal(inspection.status, 0, inspection.stderr);
  const tools = JSON.parse(inspection.stdout).tools;
  for (const [id, , name] of spec) {
    fixture.config.bindings.find(row => row.name === name).fingerprint =
      tools.find(tool => tool.server === id && tool.tool === "write_file").fingerprint;
  }
  fixture.write();
  assert.deepEqual([first.count(), second.count()], [0, 0]);

  const timingsMs = {};
  const timed = async (name, action) => {
    const start = performance.now();
    const value = await action();
    timingsMs[name] = performance.now() - start;
    return value;
  };
  const coldStart = performance.now();
  let peer = raw(t, fixture);
  let endpoint = await waitForHttpEndpoint(peer, 40_000);
  timingsMs.coldOwnerReady = performance.now() - coldStart;
  assert.equal((await fetch(endpoint.replace("/mcp", "/healthz"))).status, 204);
  const { digest: snapshot } = enroll(fixture, ["fixture", "vault", "mirror", "remote"]);
  const expires = Math.floor(Date.now() / 1000) + 240;
  const credentialFile = name => local(name + ".credential");
  const credential = name => readFileSync(credentialFile(name)).toString("hex");
  let lifecycle = 0;
  function control(args, signer) {
    const result = operator(fixture, ["contexts", ...args.map(String)], signer ? { credential: credentialFile(signer) } : {});
    assert.equal(result.status, 0, result.stderr);
    return JSON.parse(result.stdout);
  }
  function amend(change, signer) {
    writeFileSync(local("change.json"), JSON.stringify(change));
    assert.equal(control(["apply", lifecycle, local("change.json"), "--confirm"], signer).revision, ++lifecycle);
  }
  for (const name of ["session-a", "session-b"]) {
    assert.equal(control(["create-session", name, snapshot, 5, expires, lifecycle, credentialFile(name)]).revision, ++lifecycle);
    amend({ action: "set_session", id: name, status: "active" });
    amend({ action: "create_workflow", id: "flow-" + name, session: name, budget: 4 });
    amend({ action: "set_workflow", id: "flow-" + name, status: "active" });
  }
  amend({ action: "set_principal", id: "reviewer", role: "security_operator", sessions: ["session-a"] });
  control(["open-login", "reviewer", expires, lifecycle++, credentialFile("reviewer")]);
  async function stdio(id, name, args, scope = "session-a") {
    const packet = request(id, "tools/call", { name, arguments: args });
    packet.params._meta["io.writwell/contextCredential"] = credential(scope);
    peer.send(packet);
    const result = await peer.next();
    assert.equal(result.id, id);
    return result;
  }
  function http(id, name, args, scope = "session-a", extra = {}) {
    const packet = request(id, "tools/call", { name, arguments: args });
    return fetch(endpoint, {
      method: "POST", redirect: "error", body: JSON.stringify(packet), signal: AbortSignal.timeout(12_000),
      headers: {
        accept: "application/json, text/event-stream", "content-type": "application/json",
        "mcp-method": "tools/call", "mcp-name": name, "mcp-protocol-version": revision,
        ...(scope ? { authorization: "Bearer " + credential(scope) } : {}), ...extra,
      },
    });
  }
  const counts = () => [...allCounts().slice(0, 2), first.count(), second.count()];
  const sdk = new Client({ name: "independent-http-fixture", version: "1.0.0" }, {
    versionNegotiation: { mode: { pin: revision } },
  });
  await sdk.connect(new StreamableHTTPClientTransport(new URL(endpoint), {
    requestInit: { headers: { authorization: "Bearer " + credential("session-b") } },
  }));
  fixture.cleanup.push(() => sdk.close());
  assert.ok((await timed("authenticatedHttpList", () => sdk.listTools())).tools.some(tool => tool.name === "remote_note"));
  if (python) {
    const probe = spawnSync(python, [pythonFixture, "probe", endpoint, credentialFile("session-b")], {
      timeout: 12_000, encoding: "utf8"
    });
    assert.equal(probe.status, 0, probe.stderr);
  }
  assert.equal(counts().reduce((sum, count) => sum + count), 0);
  assert.equal((await timed("stdioToStdio", () => stdio("local", "write_note", { path: "allowed.txt", value: "stdio-local" }))).result.structuredContent.written, "allowed.txt");
  assert.equal((await timed("stdioToTls", () => stdio("remote", "mirror_note", { path: "mirrored.txt", value: "stdio-remote" }))).result.structuredContent.written, "mirrored.txt");
  const pending = await (await http(3, "write_note", { path: "approval.txt", value: "cross-transport grant" })).json();
  assert.equal(pending.error.code, -32031);
  assert.deepEqual(counts(), [0, 1, 1, 0]);
  const pendingRow = control(["list"], "reviewer").requests.find(row => row.id === pending.error.data.challenge);
  amend({ action: "review", id: pendingRow.id, commitment: pendingRow.commitment, approve: true }, "reviewer");
  assert.deepEqual(counts(), [0, 1, 1, 0], "approval does not execute the tool");
  const approved = await timed("httpToHttp", () => sdk.callTool({ name: "remote_note", arguments: { path: "remote.txt", value: "http-remote" } }));
  if (python) assert.deepEqual(approved.content, [{ type: "text", text: "remote.txt" }]);
  else assert.equal(approved.structuredContent.written, "remote.txt");
  const localRequest = { path: "approval.txt", value: "cross-transport grant" };
  const accepted = await timed("httpToStdioWithGrant", async () => (await http(4, "write_note", localRequest)).json());
  assert.equal(accepted.result.structuredContent.written, "approval.txt");
  assert.ok((await stdio("reuse", "write_note", localRequest)).error);
  assert.equal((await (await http(5, "write_note", { path: "denied.txt", value: "denied" })).json()).error.code, -32030);
  assert.equal((await http(6, "write_note", localRequest, "")).status, 401);
  assert.equal((await http(7, "write_note", localRequest, "session-b", { "mcp-session-id": "obsolete" })).status, 400);
  assert.equal((await http(8, "write_note", localRequest, "session-b", { origin: "http://127.0.0.1" })).status, 403);
  assert.equal((await (await http(9, "write_note", { path: 5, value: "invalid" })).json()).error.code, -32602);
  assert.equal((await http(14, "write_note", localRequest, "session-b", { "mcp-name": "remote_note" })).status, 400);
  assert.equal((await http(15, "write_note", { path: "second.txt", value: "x".repeat(fixture.config.limits.request_bytes) }, "session-b")).status, 413);
  assert.deepEqual(counts(), [0, 2, 1, 1]);

  amend({ action: "set_session", id: "session-a", status: "revoked" });
  assert.equal((await http(10, "write_note", { path: "second.txt", value: "revoked" })).status, 401);
  const lost = await (await http(11, "mirror_note", { path: "mirrored.txt", value: "observe effect then lose response" }, "session-b")).json();
  assert.equal(lost.error.code, -32035);
  assert.equal(lost.error.data.outcome, "execution_unknown");
  const beforeRestart = counts();
  assert.deepEqual(beforeRestart, [0, 2, 2, 1]);
  await sdk.close();
  peer.child.stdin.end();
  assert.deepEqual(await peer.exited, [0, null]);
  await assert.rejects(fetch(endpoint.replace("/mcp", "/healthz"), {signal:AbortSignal.timeout(3_000)}));
  const restart = performance.now();
  peer = raw(t, fixture);
  endpoint = await waitForHttpEndpoint(peer, 40_000);
  timingsMs.restartOwnerReady = performance.now() - restart;
  assert.equal((await http(12, "write_note", { path: "second.txt", value: "still revoked" })).status, 401);
  const durable = control(["list"]);
  assert.equal(durable.owner.used, 5);
  assert.deepEqual(counts(), beforeRestart);
  assert.equal((await stdio("raise-clearance", "read_confidential", { path: "confidential.txt" }, "session-b")).result.structuredContent.note, "synthetic confidential fixture");
  assert.equal((await (await http(13, "remote_note", { path: "remote.txt", value: "clearance boundary" }, "session-b")).json()).error.code, -32030);
  const beforeOffline = counts();
  peer.child.stdin.end();
  assert.deepEqual(await peer.exited, [0, null]);
  for (const [action, name] of [["key", "key.json"], ["checkpoint", "checkpoint.json"], ["export", "bundle.json"]]) {
    checked(fixture, ["evidence", action, "--config", fixture.configPath, "--out", local(name)]);
  }
  const evidence = ["--bundle", local("bundle.json"), "--trusted-key", local("key.json"), "--checkpoint", local("checkpoint.json"), "--json"];
  const exported = readFileSync(local("bundle.json"), "utf8");
  assert.ok(!exported.includes(tls.token));
  assert.ok(!exported.includes(first.endpoint));
  assert.ok(!exported.includes(credential("session-a")));
  const verification = await timed("anchoredVerificationCli", () => checked(fixture, ["evidence", "verify", ...evidence]));
  assert.equal(verification.coverage, "valid_checkpoint_anchored");
  const replay = await timed("baselineReplayCli", () => checked(fixture, ["replay", "baseline", ...evidence, "--contract", local("contract.yaml")]));
  assert.equal(replay.status, "matched");
  assert.equal(replay.contexts.final_owner_usage, 6);
  const evaluations = replay.contexts.evaluations;
  const matrix = new Set(evaluations.filter(row => row.recorded_execution === "success").map(
    row => row.ingress + " → " + (row.upstream?.kind ?? "stdio")
  ));
  assert.deepEqual([...matrix].sort(), [
    "stdio → stdio", "stdio → streamable_http", "streamable_http → stdio", "streamable_http → streamable_http",
  ]);
  assert.ok(evaluations.some(row => row.recorded_execution === "connection_unknown" && row.upstream.kind === "streamable_http"));
  const alternative = local("alternative.yaml");
  writeFileSync(alternative, policy.replace("revision: 1","revision: 2").replace("denials:\n",
    "denials:\n  - {server: remote, tool: write_file, action: write, resource: remote.txt}\n"));
  const comparison = checked(fixture, ["replay", "compare", ...evidence, "--contract", alternative, "--mode", "sequential"]);
  assert.equal(comparison.status, "compared");
  assert.ok(comparison.first_divergence);
  assert.deepEqual(comparison.contexts.evaluations.map(row => row.recorded_execution), evaluations.map(row => row.recorded_execution));
  const scenarioFile = local("transport-scenario.json"), exampleFile = local("counterexample.json");
  const model = {version: 1, grant_scope: "request_context", owner_budget: 2, max_depth: 5, max_states: 8192, max_transitions: 65536};
  writeFileSync(scenarioFile, JSON.stringify({...model, generation_scope: "matched"}));
  const restrictive = checked(fixture, ["verify", "context-check", "--scenario", scenarioFile, "--json"]);
  assert.equal(restrictive.status, "no_counterexample_within_bounds");
  writeFileSync(scenarioFile, JSON.stringify({...model, generation_scope: "any"}));
  const permissive = checked(fixture, ["verify", "context-check", "--scenario", scenarioFile, "--out", exampleFile, "--json"], 5);
  assert.equal(permissive.counterexample.property, "permit_generation");
  assert.deepEqual(checked(fixture, ["verify", "context-reproduce", "--counterexample", exampleFile, "--json"]), permissive.counterexample);
  writeFileSync(scenarioFile, JSON.stringify({...model, generation_scope: "matched", max_states: 1}));
  const limited = checked(fixture, ["verify", "context-check", "--scenario", scenarioFile, "--json"], 4);
  assert.equal(limited.status, "inconclusive_resource_limit");
  assert.deepEqual(counts(), beforeOffline);
  t.diagnostic("M10 " + JSON.stringify({
    receipts: verification.receipt_count, decisions: evaluations.length, firstDivergence: comparison.first_divergence,
    matrix: [...matrix], restrictive, counterexample: permissive.counterexample.steps, limited: limited.status,
    upstreamSdk: python ? "python" : "typescript", beforeOffline, afterOffline: counts(), releasedListener: true, timingsMs,
  }));
});


test("offline HTTPS maintenance preserves evidence and retires affected context bindings", { timeout: 120_000 }, async t => {
  const { fixture } = contextFixture(t);
  const local = name => join(fixture.root, name);
  const before = tlsMaterial(fixture, "before");
  const after = tlsMaterial(fixture, "after");
  const expired = tlsMaterial(fixture, "expired", true);
  const oldRef = "WRITWELL_UPSTREAM_MAINTENANCE_OLD";
  const newRef = "WRITWELL_UPSTREAM_MAINTENANCE_NEW";
  process.env[oldRef] = before.token;
  process.env[newRef] = after.token;
  t.after(() => { delete process.env[oldRef]; delete process.env[newRef]; });
  let upstream = await remote(fixture, "maintenance", "json", expired);
  const expiredConfig = local("expired-tls.json");
  const expiredSetup = structuredClone(fixture.config);
  const original = expiredSetup.upstreams.findIndex(server => server.id === "mirror");
  expiredSetup.upstreams[original] = {
    id: "mirror", transport: "streamable_http", endpoint: upstream.endpoint, address: "127.0.0.1",
    tls_ca_pem: expired.ca,
  };
  expiredSetup.bindings.find(row => row.name === "mirror_note").flow =
    {kind:"transfer", classification:"public", destination:"public-drop"};
  writeFileSync(expiredConfig, JSON.stringify(expiredSetup));
  assert.match(cli({...fixture, configPath: expiredConfig}, "inspect").stderr, /TlsTrust/);
  assert.equal(upstream.count(), 0);
  await upstream.stop();
  upstream = await remote(fixture, "maintenance", "json", before);
  const port = upstream.port;
  fixture.config.mcp_http = "127.0.0.1:0";
  fixture.config.upstreams = fixture.config.upstreams.filter(server => server.id !== "mirror");
  fixture.config.upstreams.push({
    id: "mirror", transport: "streamable_http", endpoint: upstream.endpoint, address: "127.0.0.1",
    tls_ca_pem: before.ca, credential: { environment: oldRef, revision: 1 },
  });
  const binding = fixture.config.bindings.find(row => row.name === "mirror_note");
  binding.flow = {kind: "transfer", classification: "public", destination: "public-drop"};
  fixture.write();
  const inspected = cli(fixture, "inspect");
  assert.equal(inspected.status, 0, inspected.stderr);
  binding.fingerprint = JSON.parse(inspected.stdout).tools.find(tool => tool.server === "mirror" && tool.tool === "write_file").fingerprint;
  fixture.write();

  let peer = raw(t, fixture);
  await waitForHttpEndpoint(peer, 40_000);
  const {digest: base, revision: enrolled} = enroll(fixture);
  let registryRevision = enrolled;
  let lifecycle = 0;
  const expect = (result, expected = 0) => {
    assert.equal(result.status, expected, result.stdout + result.stderr);
    assert.ok(!result.stderr.includes(before.token) && !result.stderr.includes(after.token));
    return result;
  };
  const amend = change => {
    const file = local("maintenance-context-change.json");
    writeFileSync(file, JSON.stringify(change));
    const result = expect(operator(fixture, ["contexts", "apply", String(lifecycle), file, "--confirm"]));
    assert.equal(JSON.parse(result.stdout).revision, ++lifecycle);
  };
  const context = (name, snapshot) => {
    const path = local(name + ".credential");
    const expires = String(Math.floor(Date.now() / 1000) + 480);
    const result = expect(operator(fixture, ["contexts", "create-session", name, snapshot, "3", expires, String(lifecycle), path]));
    assert.equal(JSON.parse(result.stdout).revision, ++lifecycle);
    amend({action: "set_session", id: name, status: "active"});
    return readFileSync(path).toString("hex");
  };
  const call = async (id, secret, path, value) => {
    const packet = request(id, "tools/call", {name: "mirror_note", arguments: {path, value}});
    packet.params._meta["io.writwell/contextCredential"] = secret;
    peer.send(packet);
    const result = await peer.next();
    assert.equal(result.id, id);
    return result;
  };
  const stopOwner = async () => {
    peer.child.stdin.end();
    const [exit] = await peer.exited;
    assert.equal(exit, 0, peer.diagnostics());
  };
  const maintenance = (mode, current, proposed, expected = registryRevision) =>
    command(fixture, ["storage", "deployment", mode, "--config", fixture.configPath,
      "--current", current, "--candidate", proposed, "--revision", String(expected),
      ...(mode === "preview" ? [] : ["--confirm"])]);

  const originalSecret = context("old-context", base);
  assert.ok((await call(1, originalSecret, "mirrored.txt", "first effect")).result);
  assert.equal(upstream.count(), 1);
  const status = JSON.parse(expect(operator(fixture, ["status"])).stdout);
  assert.equal(status.operations.readiness, "ready");
  assert.equal(status.operations.observations.counters.dispatch_attempted, 1);
  assert.equal(status.operations.observations.counters.outcome_recorded, 1);

  const rotated = structuredClone(fixture.config);
  const replacement = rotated.upstreams.find(server => server.id === "mirror");
  replacement.tls_ca_pem = after.ca;
  replacement.credential = {environment: newRef, revision: 2};
  const candidate = local("deployment-after.json");
  writeFileSync(candidate, JSON.stringify(rotated));
  await upstream.stop();
  upstream = await remote(fixture, "maintenance", "json", after, port);
  assert.equal(replacement.endpoint, upstream.endpoint);
  const obsoleteTrust = cli(fixture, "inspect");
  assert.equal(obsoleteTrust.status, 1);
  assert.match(obsoleteTrust.stderr, /TlsTrust/);
  const wrongCredential = local("wrong-credential.json");
  const stale = structuredClone(rotated);
  stale.upstreams.find(server => server.id === "mirror").credential = {environment: oldRef, revision: 1};
  writeFileSync(wrongCredential, JSON.stringify(stale));
  const obsoleteCredential = cli({...fixture, configPath: wrongCredential}, "inspect");
  assert.equal(obsoleteCredential.status, 1);
  assert.match(obsoleteCredential.stderr, /Credential/);

  manage(fixture, ["server", "admit", "mirror", registryRevision++, candidate]);
  manage(fixture, ["server", "validate", "mirror", registryRevision++, candidate]);
  manage(fixture, ["snapshot", "create", candidate, registryRevision++]);
  assert.match(expect(maintenance("preview", fixture.configPath, candidate), 3).stderr, /another gateway owns/);
  await stopOwner();
  const operatorCredential = local(fixture.config.security.credential);
  const ownerKey = readFileSync(operatorCredential);
  try {
    writeFileSync(operatorCredential, Buffer.alloc(ownerKey.length));
    assert.match(expect(maintenance("preview", fixture.configPath, candidate), 3).stderr,
      /operator credential does not authenticate/);
  } finally {
    writeFileSync(operatorCredential, ownerKey);
  }
  let preview = JSON.parse(expect(maintenance("preview", fixture.configPath, candidate)).stdout);
  assert.deepEqual(preview.blocking_contexts, ["old-context"]);
  assert.equal(preview.commit_possible, false);
  assert.equal(preview.affected_connections.length, 1);
  assert.equal(upstream.count(), 1);
  expect(maintenance("activate", fixture.configPath, candidate), 3);
  expect(maintenance("activate", fixture.configPath, candidate, registryRevision - 1), 3);

  peer = raw(t, fixture);
  await waitForHttpEndpoint(peer, 40_000);
  const degraded = JSON.parse(expect(operator(fixture, ["status"])).stdout);
  assert.equal(degraded.operations.readiness, "upstream_degraded");
  assert.equal(degraded.operations.observations.counters.tls_trust_failure, 1);
  amend({action: "set_session", id: "old-context", status: "revoked"});
  await stopOwner();

  const changedEndpoint = local("changed-endpoint.json");
  const incompatible = structuredClone(rotated);
  incompatible.upstreams.find(server => server.id === "mirror").endpoint += "-other";
  writeFileSync(changedEndpoint, JSON.stringify(incompatible));
  expect(maintenance("activate", fixture.configPath, changedEndpoint), 3);
  delete process.env[newRef];
  preview = JSON.parse(expect(maintenance("preview", fixture.configPath, candidate)).stdout);
  assert.equal(preview.local_sources_available, false);
  expect(maintenance("activate", fixture.configPath, candidate), 3);
  process.env[newRef] = after.token;
  const selected = JSON.parse(expect(maintenance("activate", fixture.configPath, candidate)).stdout);
  assert.equal(selected.revision, ++registryRevision);
  assert.equal(selected.restart_required, true);
  assert.match(expect(command(fixture, ["gateway", "serve", "--config", fixture.configPath]), 1).stderr,
    /does not match the signed deployment selection/);

  fixture.deployment = candidate;
  peer = raw(t, fixture);
  await waitForHttpEndpoint(peer, 40_000);
  assert.ok((await call(2, originalSecret, "mirrored.txt", "revoked")).error);
  assert.equal(upstream.count(), 1);
  const rotatedSecret = context("new-context", selected.deployment);
  assert.ok((await call(3, rotatedSecret, "mirrored.txt", "second effect")).result);
  assert.equal(upstream.count(), 2);
  assert.equal(JSON.parse(expect(operator(fixture, ["contexts", "list"])).stdout).owner.used, 2);
  amend({action: "set_session", id: "new-context", status: "revoked"});
  await stopOwner();
  expect(maintenance("rollback", candidate, fixture.configPath), 3);
  assert.equal(upstream.count(), 2);

  await upstream.stop();
  upstream = await remote(fixture, "maintenance", "json", before, port);
  const rolledBack = JSON.parse(expect(maintenance("rollback", candidate, fixture.configPath)).stdout);
  assert.equal(rolledBack.deployment, base);
  assert.equal(rolledBack.revision, ++registryRevision);
  delete fixture.deployment;
  peer = raw(t, fixture);
  await waitForHttpEndpoint(peer, 40_000);
  assert.ok((await call(4, originalSecret, "mirrored.txt", "revoked after rollback")).error);
  assert.equal(upstream.count(), 2);
  await stopOwner();

  for (const [action, name] of [["key", "key.json"], ["checkpoint", "checkpoint.json"], ["export", "bundle.json"]]) {
    checked(fixture, ["evidence", action, "--config", fixture.configPath, "--out", local(name)]);
    const contents = readFileSync(local(name), "utf8");
    assert.ok(!contents.includes(before.token) && !contents.includes(after.token));
    assert.ok(!contents.includes(originalSecret) && !contents.includes(rotatedSecret));
  }
  const inputs = ["--bundle", local("bundle.json"), "--trusted-key", local("key.json"), "--checkpoint", local("checkpoint.json"), "--json"];
  const verified = checked(fixture, ["evidence", "verify", ...inputs]);
  assert.equal(verified.coverage, "valid_checkpoint_anchored");
  const replay = checked(fixture, ["replay", "baseline", ...inputs, "--contract", local("contract.yaml")]);
  assert.equal(replay.status, "matched");
  assert.equal(replay.contexts.final_owner_usage, 2);
  assert.equal(upstream.count(), 2);
  t.diagnostic("M11 " + JSON.stringify({receipts: verified.receipt_count,
    decisions: replay.contexts.evaluations.length, effects: upstream.count(), registryRevision}));
});
