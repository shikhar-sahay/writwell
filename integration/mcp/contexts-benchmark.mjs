import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { arch, cpus, platform, release } from "node:os";
import { join } from "node:path";
import { performance } from "node:perf_hooks";
import { test } from "node:test";
import { binary, cli, operator, raw, request } from "./harness.mjs";
import { checked, enroll, managedFixture } from "./management.mjs";
import { contextFixture } from "./contexts.mjs";
import { lifecycle } from "./workflow.mjs";

const warmups = 2;
const samples = 10;
const total = warmups + samples;
const file = index => "benchmark-" + String.fromCharCode(97 + index) + ".txt";
const approval = index => "approval-" + String.fromCharCode(97 + index) + ".txt";
const policySelector = (resource) =>
  "  - {server: fixture, tool: write_file, action: write, resource: " + resource + "}\n";

function summarize(raw) {
  assert.equal(raw.length, samples);
  const ordered = [...raw].sort((a,b) => a-b);
  return {
    milliseconds: raw,
    median_ms: (ordered[4]+ordered[5])/2,
    p95_ms: ordered[Math.ceil(samples*0.95)-1],
  };
}

test("measure equivalent durable dispatch and scoped authorization stages", {timeout:360_000}, async t => {
  const output = process.env.WRITWELL_BENCH_REPORT;
  const source = process.env.WRITWELL_BENCH_COMMIT;
  assert.ok(output && process.env.WRITWELL_BINARY);
  assert.match(source,/^[0-9a-f]{40}$/);
  const data = {};
  for (const scoped of [false,true]) {
    const {fixture,allCounts} = scoped ? contextFixture(t) : managedFixture(t);
    const local = name => join(fixture.root,name);
    const policy = local("contract.yaml");
    const permissions = Array.from({length:total},(_,i) => policySelector(file(i))+policySelector(approval(i))).join("");
    const approvals = Array.from({length:total},(_,i) => policySelector(approval(i))).join("");
    writeFileSync(policy,readFileSync(policy,"utf8").replace("max_dispatches: 6","max_dispatches: 64")
      .replace("permissions:\n","permissions:\n"+permissions).replace("approvals:\n","approvals:\n"+approvals));
    if (scoped) { fixture.config.context_budget = 64; fixture.write(); }
    const peak = {};
    async function measure(name,index,run) {
      const start=performance.now();
      const value=await run();
      if (index>=warmups) (peak[name]??=[]).push(performance.now()-start);
      return value;
    }
    const peer=raw(t,fixture);
    peer.send(request("ready","server/discover"));
    assert.ok((await peer.next()).result);
    const {digest}=enroll(fixture);
    let revision=0;
    const expires=Math.floor(Date.now()/1000)+900;
    const control=(args,principal)=>{
      const result=operator(fixture,["contexts",...args.map(String)],{credential:principal && local(principal)});
      assert.equal(result.status,0,result.stderr);
      return JSON.parse(result.stdout);
    };
    function amend(change,principal) {
      writeFileSync(local("change.json"),JSON.stringify(change));
      const result=control(["apply",revision,local("change.json"),"--confirm"],principal);
      assert.equal(result.revision,++revision);
    }
    if (scoped) {
      for (const id of ["session-a","session-b"]) {
        assert.equal(control(["create-session",id,digest,40,expires,revision,local(id)]).revision,++revision);
        amend({action:"set_session",id,status:"active"});
        const flow="flow-"+id;
        amend({action:"create_workflow",id:flow,session:id,budget:40});
        amend({action:"set_workflow",id:flow,status:"active"});
      }
      amend({action:"set_principal",id:"reviewer",role:"security_operator",sessions:["session-a","session-b"]});
      control(["open-login","reviewer",expires,revision++,local("reviewer")]);
    } else {
      lifecycle(fixture,"create",0);
      lifecycle(fixture,"activate",1);
    }
    const send=async (id,path,context) => {
      const frame=request(id,"tools/call",{name:"write_note",arguments:{path,value:"synthetic benchmark"}});
      if (scoped) frame.params._meta["io.writwell/contextCredential"]=readFileSync(local(context)).toString("hex");
      peer.send(frame);
      return peer.next();
    };
    for(let i=0; i<total; i++) {
      const context=i%2===0 ? "session-a" : "session-b";
      await measure("signed_dispatch",i,async()=>{
        assert.equal((await send("dispatch-"+i,file(i),context)).result.structuredContent.written,file(i));
      });
      if (scoped) {
        const pending=await measure("approval_challenge",i,async()=>{
          const result=(await send("challenge-"+i,approval(i),context)).error;
          assert.equal(result.code,-32031);
          return result.data.challenge;
        });
        const visible=await measure("scope_filtered_lookup",i,()=>control(["list"],"reviewer"));
        const row=visible.requests.find(item=>item.id===pending);
        await measure("scoped_approval_transaction",i,()=>amend(
          {action:"review",id:row.id,approve:true,commitment:row.commitment},"reviewer"));
        await measure("approved_signed_dispatch",i,async()=>{
          assert.equal((await send("resubmit-"+i,approval(i),context)).result.structuredContent.written,approval(i));
        });
      }
    }
    if (scoped) {
      for (let i=0;i<total;i++) {
        const name="login-"+i;
        const {login}=control(["open-login","reviewer",expires,revision++,local(name)]);
        await measure("signed_login_revocation",i,()=>amend({action:"revoke_login",id:login}));
      }
    }
    peer.child.stdin.end();
    assert.deepEqual(await peer.exited,[0,null]);
    for(let i=0;i<total;i++) {
      await measure("catalog_inspection",i,()=>assert.equal(cli(fixture,"inspect").status,0));
    }
    for(const [action,name] of [["export","bundle.json"],["key","key.json"],["checkpoint","checkpoint.json"]]) {
      checked(fixture,["evidence",action,"--config",fixture.configPath,"--out",local(name)]);
    }
    const flags=["--bundle",local("bundle.json"),"--trusted-key",local("key.json"),"--checkpoint",local("checkpoint.json"),"--json"];
    for(let i=0;i<total;i++) {
      await measure("anchored_verification",i,()=>assert.equal(checked(fixture,["evidence","verify",...flags]).coverage,"valid_checkpoint_anchored"));
      await measure("baseline_replay",i,()=>assert.equal(checked(fixture,["replay","baseline",...flags,"--contract",policy]).status,"matched"));
    }
    assert.deepEqual(allCounts(),[0,scoped?2*total:total,0]);
    data[scoped?"multi_context":"legacy_managed"]=Object.fromEntries(Object.entries(peak).map(([name,values])=>[name,summarize(values)]));
  }
  const result={
    source,binary_sha256:createHash("sha256").update(readFileSync(binary)).digest("hex"),
    environment:{os:platform(),release:release(),arch:arch(),cpu:cpus()[0].model,node:process.version},
    warmups,samples,data,
  };
  writeFileSync(output,JSON.stringify(result,null,2)+"\n",{flag:"wx"});
  t.diagnostic(JSON.stringify(Object.fromEntries(Object.entries(data).map(([group,metrics])=>[group,
    Object.fromEntries(Object.entries(metrics).map(([name,value])=>[name,[value.median_ms,value.p95_ms]]))]))));
});
