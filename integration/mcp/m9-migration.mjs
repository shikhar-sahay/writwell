import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { isAbsolute, join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { test } from "node:test";
import { connect, operator, raw, request, tool, waitFor } from "./harness.mjs";
import { lifecycle, readConfidential } from "./workflow.mjs";
import { enroll, managedFixture } from "./management.mjs";

test("an actual M8 managed workflow migrates with its registry, accounting and signature bytes", { timeout: 110_000 }, async (t) => {
  const legacy = process.env.WRITWELL_BINARY;
  const current = process.env.WRITWELL_M9_MIGRATION_BINARY;
  assert.ok(legacy && current && isAbsolute(legacy) && isAbsolute(current) && legacy !== current,
    "select verified, distinct M8 and M9 executables");
  const { fixture, allCounts } = managedFixture(t);
  fixture.config.upstreams[0].args = [fixture.config.upstreams[0].args[0], "package-recovery"];
  fixture.config.limits.request_ms = 8_000;
  fixture.write();

  const first = await connect(t, fixture);
  enroll(fixture);
  lifecycle(fixture, "create", 0);
  lifecycle(fixture, "activate", 1);
  await readConfidential(first.client);
  await tool(first.client, "write_note", "allowed.txt");
  let challenge;
  await assert.rejects(tool(first.client, "write_note", "approval.txt"), (error) => {
    challenge = error.data?.challenge;
    return error.code === -32031 && Boolean(challenge);
  });
  const approval = operator(fixture, ["approvals", "approve", challenge], { input: "APPROVE " + challenge + "\n" });
  assert.equal(approval.status, 0, approval.stderr);
  await tool(first.client, "write_note", "approval.txt");
  await first.close();

  const peer = raw(t, fixture);
  peer.send(request("ready", "tools/list"));
  assert.ok((await peer.next()).result.tools.length > 0);
  const owned = fixture.config.upstreams.map(({ working_directory }) =>
    Number(readFileSync(join(working_directory, "upstream.pid"), "utf8")));
  assert.ok(owned.every(pid => Number.isSafeInteger(pid) && pid > 0 && pid !== process.pid));
  assert.equal(new Set(owned).size, owned.length);
  peer.send(request("interrupted", "tools/call", {
    name: "write_note", arguments: { path: "second.txt", value: "synthetic migration witness" },
  }));
  await waitFor(() => fixture.exists("second.txt"), 8_000);
  assert.equal(peer.child.kill(), true);
  await peer.exited;
  for (const pid of owned) {
    await waitFor(() => {
      try { process.kill(pid, 0); }
      catch (error) {
        if (error.code === "ESRCH") return true;
        throw error;
      }
      return false;
    }, 12_000, "the interrupted legacy gateway's fixture process did not exit");
  }
  assert.deepEqual(allCounts(), [1, 3, 0]);
  const resumed = await connect(t, fixture);
  await resumed.close();
  assert.deepEqual(allCounts(), [1, 3, 0]);

  function inspect() {
    const db = new DatabaseSync(join(fixture.root, fixture.config.security.database), { readOnly: true });
    try {
      return {
        version: db.prepare("PRAGMA user_version").get().user_version,
        sessions: db.prepare("SELECT * FROM sessions").all(),
        workflows: db.prepare("SELECT * FROM workflows").all(),
        requests: db.prepare("SELECT * FROM requests ORDER BY id").all(),
        registry: db.prepare("SELECT * FROM management_head").all(),
        servers: db.prepare("SELECT * FROM server_revisions ORDER BY digest").all(),
        policies: db.prepare("SELECT * FROM policy_revisions ORDER BY digest").all(),
        snapshots: db.prepare("SELECT * FROM configuration_snapshots ORDER BY digest").all(),
      };
    } finally { db.close(); }
  }
  function run(binary, args) {
    const result = spawnSync(binary, args, { cwd: fixture.root, timeout: 18_000, encoding: "utf8" });
    assert.equal(result.status, 0, result.stderr);
    return result.stdout;
  }
  const before = inspect();
  assert.equal(before.version, 4);
  assert.equal(before.sessions[0].consumed, 4);
  assert.equal(before.servers.length,3);
  assert.equal(before.policies.length,1);
  assert.equal(before.snapshots.length,1);
  assert.equal(before.sessions[0].classification, 2);
  assert.equal(before.workflows[0].status, "active");
  assert.ok(before.requests.some(row => row.approval === "consumed" && row.phase === "success"));
  assert.ok(before.requests.some(row => row.phase === "recovered_unknown"));
  for (const [action, output] of [["key","key.json"],["checkpoint","anchor.json"],["export","old.json"]]) {
    run(legacy, ["evidence", action, "--config", fixture.configPath, "--out", output]);
  }
  run(current, ["evidence", "export", "--config", fixture.configPath, "--out", "new.json"]);
  run(current, ["evidence", "key", "--config", fixture.configPath, "--out", "new-key.json"]);
  for (const [old, updated] of [["old.json","new.json"],["key.json","new-key.json"]]) {
    assert.deepEqual(readFileSync(join(fixture.root, old)), readFileSync(join(fixture.root, updated)));
  }
  const after = inspect();
  assert.deepEqual(after, { ...before, version: 5 });
  const report = JSON.parse(run(current, ["evidence", "verify", "--bundle", "new.json",
    "--trusted-key", "key.json", "--checkpoint", "anchor.json", "--json"]));
  assert.equal(report.coverage, "valid_checkpoint_anchored");
  assert.deepEqual(allCounts(), [1, 3, 0]);
  t.diagnostic(JSON.stringify({ old_schema: before.version, new_schema:after.version,
    preserved_requests:after.requests.length, consumed:after.sessions[0].consumed,
    anchored_receipts:report.receipt_count, upstream_before_and_after:allCounts(),
    signing_identity_match:true, receipt_bytes_match:true }));
});
