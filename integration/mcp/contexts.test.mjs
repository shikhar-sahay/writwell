import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { initialize, operator, raw, request, waitFor } from "./harness.mjs";
import { checked, enroll } from "./management.mjs";
import { contextFixture } from "./contexts.mjs";

test("one gateway isolates three contexts, scoped grants and shared budget", { timeout: 210_000 }, async t => {
  const {fixture,allCounts,wrappers} = contextFixture(t);
  const local = name => join(fixture.root,name);
  initialize(fixture);
  let peer=raw(t,fixture);
  peer.send(request("ready","tools/list"));
  assert.ok((await peer.next()).result.tools.length>=4);
  const {digest:snapshot}=enroll(fixture);
  let revision=0;
  const expires=Math.floor(Date.now()/1000)+180;
  const credential=name=>local(name+".credential");
  function control(args,as,expected=0) {
    const result=operator(fixture,["contexts",...args.map(String)],{credential:as && credential(as)});
    assert.equal(result.status,expected,result.stderr);
    return expected===0 ? JSON.parse(result.stdout) : result;
  }
  function amend(change,as,expected=0) {
    const file=local("change.json");
    writeFileSync(file, JSON.stringify(change));
    const updated=control(["apply",revision,file,"--confirm"],as,expected);
    if (!expected) assert.equal(updated.revision,++revision);
  }
  function submit(id,name,args,as) {
    const message=request(id,"tools/call",{name,arguments:args});
    if (as) message.params._meta["io.writwell/contextCredential"]=readFileSync(credential(as)).toString("hex");
    peer.send(message);
  }
  async function call(id,name,args,as) {
    submit(id,name,args,as);
    const result=await peer.next();
    assert.equal(result.id,id);
    return result;
  }
  for (const id of ["session-a","session-b","session-c"]) {
    assert.equal(control(["create-session",id,snapshot,4,expires,revision,credential(id)]).revision,++revision);
    amend({action:"set_session",id,status:"active"});
  }
  for(const [id,session] of [["workflow-a","session-a"],["workflow-b","session-b"]]) {
    amend({action:"create_workflow",id,session,budget:3});
    amend({action:"set_workflow",id,status:"active"});
  }
  amend({action:"set_principal",id:"reviewer",role:"security_operator",sessions:["session-a"]});
  amend({action:"set_principal",id:"auditor",role:"auditor",sessions:["session-a","session-b"]});
  const auditor=control(["open-login","auditor",expires,revision++,credential("auditor")]).login;
  control(["open-login","reviewer",expires,revision++,credential("reviewer")]);
  assert.equal((await call("spoof","write_note",{path:"allowed.txt",value:"blocked"})).error.code,-32032);
  assert.deepEqual(allCounts(),[0,0,0]);
  assert.ok((await call("read","read_confidential",{path:"confidential.txt"},"session-a")).result.structuredContent.note);
  amend({action:"set_workflow",id:"workflow-a",status:"revoked"});
  amend({action:"create_workflow",id:"workflow-a-next",session:"session-a",budget:2});
  amend({action:"set_workflow",id:"workflow-a-next",status:"active"});
  assert.ok((await call("transfer","export_note",{path:"export.txt",value:"held"},"session-a")).error);
  assert.equal((await call("other","mirror_note",{path:"mirrored.txt",value:"independent"},"session-b")).result.structuredContent.written,"mirrored.txt");
  const args={path:"approval.txt",value:"request bound"};
  const pending=(await call("pending","write_note",args,"session-a")).error;
  assert.equal(pending.code,-32031);
  const scoped=control(["list"],"reviewer");
  assert.deepEqual(scoped.sessions.map(row=>row.id),["session-a"]);
  const record=scoped.requests.find(row=>row.id===pending.data.challenge);
  const review={action:"review",id:record.id,commitment:record.commitment,approve:true};
  amend(review,"auditor",1);
  amend({action:"set_session",id:"session-b",status:"revoked"},"reviewer",1);
  amend(review,"reviewer");
  const substitute=(await call("substitute","write_note",args,"session-b")).error;
  assert.equal(substitute.code,-32031);
  assert.notEqual(substitute.data.challenge,record.id);
  assert.equal((await call("approved","write_note",args,"session-a")).result.structuredContent.written,"approval.txt");
  assert.ok((await call("reuse","write_note",args,"session-a")).error);
  amend({action:"revoke_login",id:auditor});
  control(["list"],"auditor",1);
  amend({action:"set_workflow",id:"workflow-a-next",status:"revoked"},"reviewer");
  assert.equal((await call("revoked","write_note",{path:"allowed.txt",value:"revoked"},"session-a")).error.code,-32032);
  const spoof = request("context-id", "tools/call", {
    name:"write_note", arguments:{path:"allowed.txt",value:"spoofed"}, session:"session-a",
  });
  spoof.params._meta["io.writwell/contextCredential"] = readFileSync(credential("session-c")).toString("hex");
  peer.send(spoof);
  assert.equal((await peer.next()).error.code,-32602);
  submit("final-winner","write_note",{path:"allowed.txt",value:"shared final"},"session-b");
  submit("final-loser","write_note",{path:"second.txt",value:"blocked"},"session-c");
  const responses = new Map();
  for (let index=0; index<2; index++) {
    const frame=await peer.next();
    responses.set(frame.id,frame);
  }
  assert.equal(responses.get("final-winner").result.structuredContent.written,"allowed.txt");
  const rejected = responses.get("final-loser").error.code;
  assert.ok([-32036,-32033].includes(rejected), "queued request is either busy or budget-exhausted");
  if (rejected === -32036) {
    assert.equal((await call("exhausted","write_note",{path:"second.txt",value:"blocked"},"session-c")).error.code,-32033);
  }
  assert.equal(fixture.exists("second.txt"),false);
  assert.deepEqual(allCounts(),[1,2,1]);
  peer.child.stdin.end();
  assert.deepEqual(await peer.exited,[0,null]);
  const pinned=wrappers.get("fixture");
  writeFileSync(pinned.entry,pinned.source+"// changed fixture\n");
  const refused=raw(t,fixture);
  refused.send(request("drift", "tools/list"));
  const catalog = (await refused.next()).result.tools;
  assert.ok(!catalog.some(tool => tool.name === "write_note"), "changed entrypoint is not exposed");
  assert.ok(catalog.some(tool => tool.name === "mirror_note"), "unaffected server remains available");
  refused.child.stdin.end();
  assert.deepEqual(await refused.exited,[0,null]);
  assert.deepEqual(allCounts(),[1,2,1]);
  writeFileSync(pinned.entry,pinned.source);
  peer=raw(t,fixture);
  peer.send(request("restart","server/discover"));
  assert.ok((await peer.next()).result);
  const durable=control(["list"]);
  assert.equal(durable.owner.used,4);
  assert.equal(durable.sessions.find(row=>row.id==="session-a").confidentiality,"confidential");
  assert.equal(durable.workflows.find(row=>row.id==="workflow-a-next").workflow.status,"revoked");
  peer.child.stdin.end();
  assert.deepEqual(await peer.exited,[0,null]);
  for (const [action,name] of [["key","key.json"],["checkpoint","checkpoint.json"],["export","bundle.json"]]) {
    checked(fixture,["evidence",action,"--config",fixture.configPath,"--out",local(name)]);
  }
  const verified=checked(fixture,["evidence","verify","--bundle",local("bundle.json"),"--trusted-key",local("key.json"),
    "--checkpoint",local("checkpoint.json"),"--json"]);
  assert.equal(verified.coverage,"valid_checkpoint_anchored");
  const analysis=["--bundle",local("bundle.json"),"--trusted-key",local("key.json"),
    "--checkpoint",local("checkpoint.json"),"--json"];
  const baseline=checked(fixture,["replay","baseline",...analysis,"--contract",local("contract.yaml")]);
  assert.equal(baseline.status,"matched");
  assert.equal(baseline.contexts.final_owner_usage,4);
  const alternative=readFileSync(local("contract.yaml"),"utf8").replace("denials:\n",
    "denials:\n  - {server: mirror, tool: write_file, action: write, resource: mirrored.txt}\n");
  writeFileSync(local("counterfactual.yaml"),alternative);
  const counterfactual=checked(fixture,["replay","compare",...analysis,"--contract",local("counterfactual.yaml")]);
  assert.equal(counterfactual.status,"compared");
  assert.ok(counterfactual.first_divergence);
  const exported=readFileSync(local("bundle.json"),"utf8");
  for (const id of ["session-a","session-b","session-c","auditor","reviewer"]) {
    assert.ok(!exported.includes(readFileSync(credential(id)).subarray(-32).toString("hex")));
  }
  assert.ok(!exported.includes("request bound"),"raw synthetic argument values are not exported");
  const damaged=JSON.parse(exported);
  damaged.receipts.find(row=>row.event.kind==="context_v1").event.change.budget=5;
  writeFileSync(local("tampered.json"),JSON.stringify(damaged));
  checked(fixture,["evidence","verify","--bundle",local("tampered.json"),"--trusted-key",local("key.json"),"--json"],3);
  const scenario = local("context-scenario.json");
  const counterexample = local("context-counterexample.json");
  const model = {version:1, grant_scope:"request_context", owner_budget:2,
    max_depth:4, max_states:4096, max_transitions:32768};
  writeFileSync(scenario,JSON.stringify(model));
  const safe = checked(fixture,["verify","context-check","--scenario",scenario,"--json"]);
  assert.equal(safe.status,"no_counterexample_within_bounds");
  writeFileSync(scenario,JSON.stringify({...model,grant_scope:"any_context"}));
  const unsafe = checked(fixture,["verify","context-check","--scenario",scenario,"--out",counterexample,"--json"],5);
  assert.equal(unsafe.counterexample.steps.length,3);
  assert.deepEqual(checked(fixture,["verify","context-reproduce","--counterexample",counterexample,"--json"]),unsafe.counterexample);
  writeFileSync(scenario,JSON.stringify({...model,max_states:1}));
  const limited = checked(fixture,["verify","context-check","--scenario",scenario,"--json"],4);
  assert.equal(limited.status,"inconclusive_resource_limit");
  assert.deepEqual(allCounts(),[1,2,1]);
  t.diagnostic(JSON.stringify({contexts:3,workflows:3,shared:durable.owner.used,anchored:verified.receipt_count,upstreams:allCounts(),baseline:baseline.contexts.evaluations.length,divergence:counterfactual.first_divergence,model:{states:safe.reached_states,transitions:safe.attempted_transitions,counterexample:unsafe.counterexample.steps,status:limited.status}}));
});

test("a killed scoped gateway keeps the final reservation and never redispatches", {timeout:150_000}, async t => {
  const {fixture,allCounts}=contextFixture(t,{recovery:true});
  const file=name=>join(fixture.root,name);
  let peer=raw(t,fixture);
  peer.send(request("ready","server/discover"));
  assert.ok((await peer.next()).result);
  const {digest}=enroll(fixture);
  const auth=file("scope.credential");
  const expires=Math.floor(Date.now()/1000)+180;
  const ctl=args=>{
    const result=operator(fixture,["contexts",...args.map(String)]);
    assert.equal(result.status,0,result.stderr);
    return JSON.parse(result.stdout);
  };
  assert.equal(ctl(["create-session","recoverable",digest,2,expires,0,auth]).revision,1);
  writeFileSync(file("activate.json"),JSON.stringify({action:"set_session",id:"recoverable",status:"active"}));
  assert.equal(ctl(["apply",1,file("activate.json"),"--confirm"]).revision,2);
  const send=id=>{
    const frame=request(id,"tools/call",{name:"write_note",arguments:{path:"second.txt",value:"real durable witness"}});
    frame.params._meta["io.writwell/contextCredential"]=readFileSync(auth).toString("hex");
    peer.send(frame);
  };
  const upstreams=fixture.config.upstreams.map(upstream=>
    Number(readFileSync(join(upstream.working_directory,"upstream.pid"),"utf8")));
  assert.equal(new Set(upstreams).size,3);
  assert.ok(upstreams.every(pid=>Number.isSafeInteger(pid) && pid>0 && pid!==process.pid));
  async function waitForRetirement() {
    for (const pid of upstreams) {
      await waitFor(()=>{
        try { process.kill(pid,0); }
        catch (error) {
          if (error.code === "ESRCH") return true;
          throw error;
        }
        return false;
      },8_000,"the interrupted fixture process must exit before temporary cleanup");
    }
  }
  fixture.cleanup.unshift(waitForRetirement);
  send("interrupted");
  await waitFor(()=>fixture.exists("second.txt"),3500,"the independent writer must finish its effect before termination");
  assert.deepEqual(allCounts(),[0,1,0]);
  writeFileSync(file("terminate.json"),JSON.stringify({action:"set_session",id:"recoverable",status:"terminated"}));
  assert.equal(ctl(["apply",2,file("terminate.json"),"--confirm"]).revision,3);
  assert.equal(peer.child.kill("SIGKILL"),true);
  const [exit,signal]=await peer.exited;
  assert.ok(signal || exit !== 0);
  await waitForRetirement();
  peer=raw(t,fixture);
  peer.send(request("ready-restored","server/discover"));
  assert.ok((await peer.next()).result);
  const state=ctl(["list"]);
  assert.equal(state.owner.used,1);
  assert.equal(state.sessions[0].used,1);
  assert.equal(state.sessions[0].status,"terminated");
  assert.equal(state.requests[0].phase.outcome,"recovered_unknown");
  send("retry-denied");
  assert.equal((await peer.next()).error.code,-32032);
  assert.deepEqual(allCounts(),[0,1,0]);
  peer.child.stdin.end();
  assert.deepEqual(await peer.exited,[0,null]);
});
