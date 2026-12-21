import assert from "node:assert/strict";
import { test } from "node:test";
import { connect, operator, raw, request, waitFor } from "./harness.mjs";
import { lifecycle, workflowFixture } from "./workflow.mjs";

test("workflow crash boundaries preserve conservative accounting and observed outcomes", { timeout: 65_000 }, async (t) => {
  for (const [window, expected, invoked] of [
    ["before-reservation", null, 0],
    ["reserved", "recovered_unknown", 0],
    ["attempted", "recovered_unknown", 0],
    ["observed", "recovered_unknown", 1],
    ["recorded", "success", 1],
  ]) {
    const { fixture, counts } = workflowFixture(t);
    const connected = await connect(t, fixture);
    lifecycle(fixture, "create", 0);
    lifecycle(fixture, "activate", 1);
    const approval = window === "reserved";
    const resource = approval ? "approval.txt" : "allowed.txt";
    const payload = "independent crash witness";
    if (approval) {
      let id;
      await assert.rejects(connected.client.callTool({ name: "write_note", arguments: { path: resource, value: payload } }),
        (error) => {
          id = error.data?.challenge;
          return error.code === -32031 && Boolean(id);
        });
      assert.equal(operator(fixture, ["approvals", "approve", id], { input: `APPROVE ${id}\n` }).status, 0);
    }
    await connected.close();

    const peer = raw(t, fixture, window);
    peer.send(request("checkpoint-gateway-ready", "tools/list"));
    const ready = await peer.next();
    assert.equal(ready.id, "checkpoint-gateway-ready");
    assert.ok(ready.result, `Gateway unavailable at ${window}: ${JSON.stringify(ready.error)}`);
    assert.deepEqual(counts(), [0, 0]);
    const submission = (id) => request(id, "tools/call", {
      name: "write_note", arguments: { path: resource, value: payload },
    });
    peer.send(submission("before-kill"));
    await waitFor(() => fixture.exists("checkpoint"), undefined, `Gateway did not reach the ${window} checkpoint`);
    assert.deepEqual(counts(), [0, invoked]);
    assert.equal(fixture.exists(resource), invoked === 1);
    assert.equal(peer.child.kill("SIGKILL"), true);
    const [code, signal] = await peer.exited;
    assert.ok(signal || code !== 0);

    const recovered = raw(t, fixture);
    recovered.send(request("ready", "tools/list"));
    assert.ok((await recovered.next()).result);
    const ledger = JSON.parse(operator(fixture, ["executions", "list"]).stdout).entries;
    assert.deepEqual(ledger.map((entry) => entry.phase), expected === null ? [] : [expected]);
    if (approval) assert.equal(ledger[0].approval, "consumed");
    const result = JSON.parse(operator(fixture, ["workflows", "inspect"]).stdout);
    assert.equal(result.workflow.status, "active");
    assert.equal(result.consumed, Number(expected !== null));
    assert.equal(result.unknown, Number(expected === "recovered_unknown"));
    if (expected !== null) {
      recovered.send(submission("no-redispatch"));
      assert.equal((await recovered.next()).error.code, -32030);
    }
    assert.deepEqual(counts(), [0, invoked]);
    recovered.child.stdin.end();
    assert.deepEqual(await recovered.exited, [0, null]);
  }
});
