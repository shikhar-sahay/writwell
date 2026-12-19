import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { isAbsolute, join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { test } from "node:test";
import { contextFixture } from "./contexts.mjs";
import { operator, raw, request, revision, waitFor } from "./harness.mjs";
import { checked, enroll } from "./management.mjs";

test("the independently verified M9 candidate can hand a populated v5 owner to M10", { timeout: 120_000 }, async t => {
  const m9 = process.env.WRITWELL_M9_BINARY;
  assert.ok(m9 && isAbsolute(m9), "set WRITWELL_M9_BINARY to the verified M9 executable");
  const { fixture } = contextFixture(t);
  fixture.binary = m9;
  const local = name => join(fixture.root, name);
  const secret = local("upgrade.credential");
  const old = raw(t, fixture);
  old.send(request("ready", "tools/list"));
  assert.ok((await old.next()).result.tools.length);
  const { digest } = enroll(fixture);
  const provisioned = operator(fixture, ["contexts", "create-session", "upgrade-session",
    digest, "3", String(Math.floor(Date.now()/1000) + 180), "0", secret]);
  assert.equal(provisioned.status, 0, provisioned.stderr);
  writeFileSync(local("activate.json"), JSON.stringify({action:"set_session",id:"upgrade-session",status:"active"}));
  const activated = operator(fixture, ["contexts", "apply", "1", local("activate.json"), "--confirm"]);
  assert.equal(activated.status, 0, activated.stderr);
  const credential = readFileSync(secret).toString("hex");
  const packet = request("old", "tools/call", {name:"write_note",arguments:{path:"allowed.txt",value:"M9 write"}});
  packet.params._meta["io.writwell/contextCredential"] = credential;
  old.send(packet);
  assert.equal((await old.next()).result.structuredContent.written, "allowed.txt");
  old.child.stdin.end();
  assert.deepEqual(await old.exited, [0, null]);

  const version = () => {
    const db = new DatabaseSync(local(fixture.config.security.database), {readOnly:true});
    try { return db.prepare("PRAGMA user_version").get().user_version; }
    finally { db.close(); }
  };
  assert.equal(version(), 5);
  for (const [action, file] of [["key","old-key.json"],["checkpoint","old-checkpoint.json"],["export","old-bundle.json"]]) {
    checked(fixture, ["evidence",action,"--config",fixture.configPath,"--out",local(file)]);
  }
  const oldProof = ["--trusted-key",local("old-key.json"),"--checkpoint",local("old-checkpoint.json"),"--json"];
  delete fixture.binary;
  fixture.config.mcp_http = "127.0.0.1:0";
  fixture.write();
  const current = raw(t, fixture);
  await waitFor(() => current.diagnostics().includes("MCP HTTP listening"), 40_000);
  const endpoint = current.diagnostics().match(/MCP HTTP listening on (http:\/\/127\.0\.0\.1:\d+\/mcp)/)[1];
  const outcome = await fetch(endpoint, {
    method:"POST", signal:AbortSignal.timeout(15_000),
    headers:{accept:"application/json, text/event-stream","content-type":"application/json",
      authorization:"Bearer "+credential,"mcp-method":"tools/call","mcp-name":"write_note","mcp-protocol-version":revision},
    body:JSON.stringify(request("new","tools/call",{name:"write_note",arguments:{path:"second.txt",value:"M10 write"}})),
  });
  assert.equal((await outcome.json()).result.structuredContent.written, "second.txt");
  current.child.stdin.end();
  assert.deepEqual(await current.exited, [0, null]);
  assert.equal(version(), 5);
  for (const [action, file] of [["key","new-key.json"],["checkpoint","new-checkpoint.json"],["export","new-bundle.json"]]) {
    checked(fixture, ["evidence",action,"--config",fixture.configPath,"--out",local(file)]);
  }
  const oldBundle = JSON.parse(readFileSync(local("old-bundle.json"), "utf8"));
  const currentBundle = JSON.parse(readFileSync(local("new-bundle.json"), "utf8"));
  assert.equal(readFileSync(local("old-key.json"), "utf8"), readFileSync(local("new-key.json"), "utf8"));
  assert.deepEqual(currentBundle.receipts.slice(0, oldBundle.receipts.length), oldBundle.receipts);
  assert.equal(checked(fixture,["evidence","verify","--bundle",local("old-bundle.json"),...oldProof]).coverage, "valid_checkpoint_anchored");
  assert.equal(checked(fixture,["evidence","verify","--bundle",local("new-bundle.json"),"--trusted-key",local("old-key.json"),
    "--checkpoint",local("new-checkpoint.json"),"--json"]).coverage, "valid_checkpoint_anchored");
  assert.equal(fixture.invocations().length,2);
  t.diagnostic(JSON.stringify({schema:version(), historical:oldBundle.receipts.length, current:currentBundle.receipts.length, effects:fixture.invocations().length}));
});
