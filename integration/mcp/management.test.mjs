import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { operator, tool, command } from "./harness.mjs";
import { lifecycle, readConfidential, vaultSelector, exitSelector } from "./workflow.mjs";
import { checked, enroll, manage, managedFixture } from "./management.mjs";

test("three managed MCP processes retain pinned policy through activation, disable and rollback", {timeout:210_000}, async (t)=>{
  const {fixture,allCounts,second,secondContract,connectTracked,closeAndConfirm}=managedFixture(t);
  t.after(() => assert.equal(existsSync(fixture.root), false));
  let {client}=await connectTracked();
  await assert.rejects(tool(client,"mirror_note","mirrored.txt"),error=>error.code===-32032);
  lifecycle(fixture,"create",0,1);
  const enrolled=enroll(fixture);
  let revision=enrolled.revision;
  const initial = manage(fixture,["inspect"]);
  assert.equal(initial.registry.bound,enrolled.digest);
  assert.ok(Number.isSafeInteger(initial.catalogs.fixture.generation));
  assert.ok(initial.catalogs.fixture.observed_at !== null);
  assert.deepEqual(allCounts(),[0,0,0]);
  lifecycle(fixture,"create",0);
  lifecycle(fixture,"activate",1);
  await tool(client,"write_note","allowed.txt","writer effect");
  await readConfidential(client);
  assert.deepEqual(allCounts(),[1,1,0]);
  manage(fixture,["server","admit","fixture",revision],1);
  manage(fixture,["server","admit","bad/id",revision],1);

  let pending;
  await assert.rejects(tool(client,"write_note","approval.txt","revoked by change"), error=>{
    pending=error.data?.challenge;
    return error.code===-32031 && Boolean(pending);
  });
  assert.equal(operator(fixture,["approvals","approve",pending],{input:`APPROVE ${pending}\n`}).status,0);
  const candidate=JSON.parse(command(fixture,["operator","--config",second,"registry","profile"]).stdout);
  manage(fixture,["policy","add",secondContract,revision++]);
  manage(fixture,["snapshot","create",second,revision],1);
  manage(fixture,["policy","validate",candidate.policy,revision++]);
  const diff=manage(fixture,["policy","compare",enrolled.profile.policy,candidate.policy]);
  assert.equal(diff.method,"structural");
  assert.equal(diff.rules.denials.added[0].server,"mirror");
  const preview=manage(fixture,["snapshot","preview",second]);
  assert.equal(preview.compatible,true);
  assert.equal(preview.bound_unchanged,enrolled.digest);
  assert.deepEqual(preview.inventory_changes,[]);
  assert.equal(preview.existing_workflows_rebound,0);
  assert.equal(preview.operator_action,"record_snapshot_before_activation");
  manage(fixture,["snapshot","create",second,revision++]);
  const next=preview.proposed;
  manage(fixture,["snapshot","activate",next,revision-1],1);
  manage(fixture,["snapshot","activate",next,revision++]);
  manage(fixture,["snapshot","bind",next,revision],1);
  assert.equal(JSON.parse(operator(fixture,["approvals","show",pending]).stdout).approval,"approved");
  const mirrored=await tool(client,"mirror_note","mirrored.txt","snapshot A permits");
  assert.equal(mirrored.structuredContent.written,"mirrored.txt");
  assert.deepEqual(allCounts(),[1,1,1]);
  const paused=JSON.parse(operator(fixture,["workflows","inspect"]).stdout);
  assert.equal(paused.management.bound,enrolled.digest);
  assert.equal(paused.confidentiality,"confidential");
  assert.equal(paused.consumed,3);
  const authorization = await tool(client,"export_note","export.txt","public exit denied").catch(error=>error);
  assert.equal(authorization.code,-32030);
  await closeAndConfirm(client);

  checked(fixture,["storage","provision","--config",second,"--from",fixture.configPath,"--capture-replay"]);
  const b={...fixture,configPath:second,initialized:true};
  assert.equal(operator(b,["init"]).status,0);
  let {client: other}=await connectTracked(b);
  assert.equal(manage(b,["inspect"]).registry.bound,next);
  lifecycle(b,"create",0,0,"synthetic-b");
  lifecycle(b,"activate",1,0,"synthetic-b");
  await assert.rejects(tool(other,"mirror_note","mirrored.txt","B denies"),error=>error.code===-32030);
  await assert.rejects(tool(other,"write_note","approval.txt","revoked by change"), error=>
    error.code===-32031 && Boolean(error.data?.challenge) && error.data.challenge!==pending);
  assert.equal(operator(b,["approvals","show",pending]).status,1);
  assert.equal(fixture.exists("approval.txt"),false);
  assert.deepEqual(allCounts(),[1,1,1]);
  await closeAndConfirm(other);

  ({client}=await connectTracked());
  assert.equal(JSON.parse(operator(fixture,["approvals","show",pending]).stdout).approval,"approved");
  manage(fixture,["server","state","fixture","disabled",revision++]);
  await assert.rejects(tool(client,"write_note","approval.txt","revoked by change"),error=>error.code===-32032);
  assert.equal(fixture.exists("approval.txt"),false);
  assert.deepEqual(allCounts(),[1,1,1]);
  await closeAndConfirm(client);
  ({client}=await connectTracked());
  const restarted = manage(fixture,["inspect"]);
  assert.equal(restarted.registry.servers.fixture.status,"disabled");
  assert.notEqual(restarted.catalogs.fixture.generation,initial.catalogs.fixture.generation);
  assert.equal(JSON.parse(operator(fixture,["approvals","show",pending]).stdout).approval,"expired");
  manage(fixture,["server","validate","fixture",revision++]);
  manage(fixture,["server","state","fixture","enabled",revision++]);
  await assert.rejects(tool(client,"write_note","approval.txt","revoked by change"),error=>error.code===-32030);
  manage(fixture,["snapshot","rollback",enrolled.digest,revision++]);
  const preserved=JSON.parse(operator(fixture,["workflows","inspect"]).stdout);
  assert.equal(preserved.management.default,enrolled.digest);
  assert.equal(preserved.management.bound,enrolled.digest);
  assert.equal(preserved.confidentiality,"confidential");
  assert.equal(preserved.consumed,3);
  assert.deepEqual(allCounts(),[1,1,1]);
  await closeAndConfirm(client);

  const local=(name)=>join(fixture.root,name);
  for (const [action,name] of [["key","public.json"],["export","bundle.json"],["checkpoint","anchor.json"]]) {
    checked(fixture,["evidence",action,"--config",fixture.configPath,"--out",local(name)]);
  }
  const flags=["--bundle",local("bundle.json"),"--trusted-key",local("public.json"),"--checkpoint",local("anchor.json"),"--json"];
  const verification=checked(fixture,["evidence","verify",...flags]);
  assert.equal(verification.management.bound,enrolled.digest);
  assert.equal(verification.coverage,"valid_checkpoint_anchored");
  const baseline=checked(fixture,["replay","baseline",...flags,"--contract",local("contract.yaml")]);
  assert.equal(baseline.status,"matched");
  assert.equal(baseline.management.bound,enrolled.digest);
  assert.equal(baseline.management.fixed_administrative_denials.length,2);
  const comparison=checked(fixture,["replay","compare",...flags,"--contract",secondContract,"--mode","sequential"]);
  assert.ok(comparison.first_divergence);
  const edited=JSON.parse(readFileSync(local("bundle.json"),"utf8"));
  edited.receipts.find(receipt=>receipt.event.kind==="management_v1").event.revision=3;
  writeFileSync(local("edited.json"),JSON.stringify(edited));
  checked(fixture,["evidence","verify","--bundle",local("edited.json"),"--trusted-key",local("public.json"),"--json"],3);
  const prefix=JSON.parse(readFileSync(local("bundle.json"),"utf8"));
  prefix.receipts.pop();
  const sort=(value)=>Array.isArray(value)?value.map(sort):value&&typeof value==="object"?
    Object.fromEntries(Object.keys(value).sort().map(key=>[key,sort(value[key])])):value;
  const hash=(domain,value)=>createHash("sha256").update(domain).update(Buffer.from([0])).update(JSON.stringify(sort(value))).digest("hex");
  const last=prefix.receipts.at(-1);
  prefix.manifest.head={sequence:last.body.sequence,commitment:hash("writwell.evidence.link.v1",last)};
  prefix.manifest_commitment=hash("writwell.evidence.manifest.v1",prefix.manifest);
  writeFileSync(local("prefix.json"),JSON.stringify(prefix));
  assert.equal(checked(fixture,["evidence","verify","--bundle",local("prefix.json"),"--trusted-key",local("public.json"),
    "--checkpoint",local("anchor.json"),"--json"],4).coverage,"valid_prefix_incomplete_checkpoint");
  const policy=readFileSync(local("contract.yaml"),"utf8");
  const alternate=policy.replace("revision: 1","revision: 4").replace("public-drop: public","public-drop: confidential");
  writeFileSync(local("unbound.yaml"),policy.replace("server: mirror","server: unenrolled"));
  assert.equal(checked(fixture,["replay","compare",...flags,"--contract",local("unbound.yaml")],4).finding,"incompatible_snapshot");
  const scenario={version:3,contract:policy,management:{server:"fixture",alternate_contract:alternate},
    session:"management-model",times:[0,31],approval_seconds:10,
    requests:[
      {payload:1,request:{id:"read",selector:vaultSelector,flow:{kind:"local",classification:"confidential"}}},
      {payload:2,request:{id:"exit",selector:exitSelector,flow:{kind:"transfer",classification:"public",destination:"public-drop"}}},
    ],invariants:[{kind:"disabled_server_no_dispatch"},{kind:"management_accounting_continuity"},
      {kind:"management_revision_safety"},{kind:"workflow_dispatch_requires_active"},
      {kind:"never_dispatch_transfer",from:"confidential",destination:"public-drop"}],
    bounds:{depth:7,states:6000,transitions:50000}};
  const check=(path,...rest)=>["verify","check","--scenario",local(path),"--json",...rest];
  writeFileSync(local("safe.json"),JSON.stringify(scenario));
  const safe=checked(fixture,check("safe.json"));
  assert.equal(safe.status,"no_counterexample_within_bounds");
  assert.equal(checked(fixture,check("safe.json","--max-states","1"),4).status,"inconclusive_resource_limit");
  scenario.contract=alternate;
  scenario.management.alternate_contract=policy;
  writeFileSync(local("unsafe.json"),JSON.stringify(scenario));
  const discovered=checked(fixture,check("unsafe.json","--out",local("counterexample.json")),5);
  assert.equal(discovered.counterexample.trace.steps.length,5);
  assert.equal(checked(fixture,["verify","reproduce","--counterexample",local("counterexample.json"),"--json"]).identity,
    discovered.counterexample.identity);
  assert.deepEqual(allCounts(),[1,1,1]);
  t.diagnostic(JSON.stringify({management_counts:allCounts(),receipts:verification.receipt_count,
    decisions:baseline.comparisons.length,divergence:comparison.first_divergence,registry_revision:preserved.management.revision,
    bounded:{safe:[safe.explored_states,safe.explored_transitions],counterexample:discovered.counterexample.trace.steps.length,
    unsafe:[discovered.explored_states,discovered.explored_transitions],depth:scenario.bounds.depth,limit:scenario.bounds.states}}));
});

test("schema mismatch is observable and never replaces the managed pin", {timeout:150_000}, async (t)=>{
  const {fixture,allCounts,connectTracked,closeAndConfirm}=managedFixture(t);
  t.after(() => assert.equal(existsSync(fixture.root), false));
  let {client}=await connectTracked();
  const enrolled=enroll(fixture);
  lifecycle(fixture,"create",0);
  lifecycle(fixture,"activate",1);
  await tool(client,"mirror_note","mirrored.txt","independent control");
  await closeAndConfirm(client);
  writeFileSync(join(fixture.root,"schema-changed"),"change the fixture schema on startup");
  ({client}=await connectTracked(fixture, ["fixture"]));
  const state=manage(fixture,["inspect"]);
  assert.equal(state.catalogs.fixture.status,"schema_mismatch");
  assert.ok(state.catalogs.fixture.mismatched.includes("write_file"));
  assert.equal(state.registry.bound,enrolled.digest);
  assert.equal(state.registry.profile.servers.fixture,enrolled.profile.servers.fixture);
  assert.ok(!(await client.listTools({})).tools.some(tool=>tool.name==="write_note"));
  await assert.rejects(tool(client,"write_note","allowed.txt"),error=>error.code===-32602);
  const result=manage(fixture,["server","validate","fixture",enrolled.revision],1);
  assert.match(result.stderr,/schema_mismatch/);
  assert.equal(manage(fixture,["inspect"]).registry.revision,enrolled.revision);
  assert.equal(fixture.exists("allowed.txt"),false);
  assert.deepEqual(allCounts(),[0,0,1]);
  await closeAndConfirm(client);
});
