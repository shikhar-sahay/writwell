import assert from "node:assert/strict";
import { mkdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";
import { cli, command, connect, operator, waitFor } from "./harness.mjs";
import { workflowFixture } from "./workflow.mjs";

export function managedFixture(t) {
  const { fixture, policy, counts } = workflowFixture(t);
  const mirror = join(fixture.root, "mirror");
  mkdirSync(mirror);
  fixture.config.managed = true;
  fixture.config.security.approval_seconds = 120;
  fixture.config.upstreams[0].args[1] = 'management';
  fixture.config.upstreams.push({ ...fixture.config.upstreams[0], id: "mirror", working_directory: mirror });
  fixture.write();
  const inspection = cli(fixture,"inspect");
  assert.equal(inspection.status,0,inspection.stderr);
  const match = JSON.parse(inspection.stdout).tools.find(tool=>tool.server==="mirror" && tool.tool==="write_file");
  fixture.config.bindings.push({ ...fixture.config.bindings[0], name:"mirror_note", server:"mirror", fingerprint:match.fingerprint });
  fixture.write();
  const enlarged = policy.replace("permissions:\n", "permissions:\n  - {server: mirror, tool: write_file, action: write, resource: mirrored.txt}\n")
    .replace("max_dispatches: 3","max_dispatches: 6");
  const restrictive = enlarged.replace("revision: 1","revision: 2").replace("denials:\n",
    "denials:\n  - {server: mirror, tool: write_file, action: write, resource: mirrored.txt}\n");
  writeFileSync(join(fixture.root,"contract.yaml"),enlarged);
  const second = join(fixture.root,"b.json");
  const secondContract = join(fixture.root,"policy-b.yaml");
  writeFileSync(secondContract,restrictive);
  const selected = structuredClone(fixture.config);
  selected.contract="policy-b.yaml";
  selected.workflow="synthetic-b";
  selected.session_id="integration-b";
  selected.security.database="managed-b/state.sqlite";
  selected.security.credential="managed-b/operator.credential";
  writeFileSync(second, JSON.stringify(selected));
  const allCounts = () => {
    const log=join(mirror,"invocations.jsonl");
    return [...counts(), existsSync(log) ? readFileSync(log,"utf8").trim().split("\n").length : 0];
  };
  const processes = new WeakMap();
  const isLive = (pid) => {
    try { process.kill(pid, 0); }
    catch (error) {
      if (error.code === "ESRCH") return false;
      throw error;
    }
    return true;
  };
  const connectTracked = async (target = fixture, unavailable = []) => {
    const { client, close } = await connect(t, target);
    const pids = fixture.config.upstreams.map(server => {
      const pid = Number(readFileSync(join(server.working_directory, "upstream.pid"), "utf8"));
      assert.ok(Number.isSafeInteger(pid) && pid > 0 && pid !== process.pid);
      assert.equal(isLive(pid), !unavailable.includes(server.id), server.id);
      return pid;
    });
    assert.equal(new Set(pids).size, 3);
    processes.set(client, { pids, close });
    return { client };
  };
  const closeAndConfirm = async (client) => {
    const owned = processes.get(client);
    assert.ok(owned);
    const { pids, close } = owned;
    await close();
    for (const pid of pids) await waitFor(() => !isLive(pid));
  };
  return { fixture, allCounts, second, secondContract, enlarged, connectTracked, closeAndConfirm };
}

export function manage(fixture, args, expected=0) {
  const result=operator(fixture,["registry", ...args.map(String)]);
  assert.equal(result.status,expected,result.stdout+result.stderr);
  return expected===0 ? JSON.parse(result.stdout) : result;
}

export function checked(fixture,args,expected=0) {
  const result=command(fixture,args);
  assert.equal(result.status,expected,result.stdout+result.stderr);
  return JSON.parse(result.stdout);
}

export function enroll(fixture, servers = ["fixture","mirror","vault"]) {
  let revision=0;
  for (const server of servers) {
    manage(fixture,["server","admit",server,revision++]);
    const validation=manage(fixture,["server","validate",server,revision++]);
    assert.equal(validation.catalog.status,"ready");
    assert.ok(Object.keys(validation.catalog.observed).length);
    manage(fixture,["server","state",server,"enabled",revision++]);
  }
  const profile=manage(fixture,["profile"]);
  manage(fixture,["policy","add",join(fixture.root,"contract.yaml"),revision++]);
  manage(fixture,["policy","validate",profile.policy,revision++]);
  manage(fixture,["snapshot","create",fixture.configPath,revision++]);
  const digest=Object.keys(manage(fixture,["inspect"]).registry.snapshots)[0];
  manage(fixture,["snapshot","activate",digest,revision++]);
  manage(fixture,["snapshot","bind",digest,revision++]);
  return { digest, revision, profile };
}
