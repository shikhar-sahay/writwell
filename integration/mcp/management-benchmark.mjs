import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { arch, cpus, platform, release } from "node:os";
import { join } from "node:path";
import { performance } from "node:perf_hooks";
import { test } from "node:test";
import { binary, connect, tool, command } from "./harness.mjs";
import { lifecycle } from "./workflow.mjs";
import { checked, enroll, manage, managedFixture } from "./management.mjs";

const warmups=4;
const samples=24;
const total=warmups+samples;
const resource=(index)=>`sample-${String.fromCharCode(97+Math.floor(index/26))}${String.fromCharCode(97+index%26)}.txt`;

function summarize(raw) {
  const ordered=raw.toSorted((a,b)=>a-b);
  assert.equal(ordered.length,samples);
  return {milliseconds:raw,median_ms:(ordered[11]+ordered[12])/2,p95_ms:ordered[Math.ceil(samples*.95)-1]};
}

test("measure optimized snapshot and management workloads with signed durability", {timeout:300_000}, async(t)=>{
  const path=process.env.WRITWELL_BENCH_REPORT;
  const commit=process.env.WRITWELL_BENCH_COMMIT;
  assert.ok(path && process.env.WRITWELL_BINARY);
  assert.match(commit,/^[a-f0-9]{40}$/);
  const rounds={};
  for (const [enabled,round] of [[false,1],[true,1],[true,2],[false,2]]) {
    const {fixture,allCounts}=managedFixture(t);
    const policyPath=join(fixture.root,"contract.yaml");
    const policy=readFileSync(policyPath,"utf8").replace("max_dispatches: 6","max_dispatches: 64").replace(
      "permissions:\n","permissions:\n"+Array.from({length:total},(_,index)=>
        `  - {server: fixture, tool: write_file, action: write, resource: ${resource(index)}}\n`).join(""));
    writeFileSync(policyPath,policy);
    if(!enabled){ delete fixture.config.managed; fixture.write(); }
    const {client}=await connect(t,fixture);
    const profile=enabled?enroll(fixture):null;
    lifecycle(fixture,"create",0);
    lifecycle(fixture,"activate",1);
    const values={};
    async function measure(name,index,fn) {
      const start=performance.now();
      await fn();
      if(index>=warmups) (values[name]??=[]).push(performance.now()-start);
    }
    for(let n=0;n<total;n++) {
      await measure("signed_dispatch",n,async()=>{
        const result=await tool(client,"write_note",resource(n),"synthetic benchmark content");
        assert.equal(result.structuredContent.written,resource(n));
      });
    }
    let revision=profile?.revision;
    if(enabled) {
      const alternative=join(fixture.root,"bench-alt.yaml");
      const alternateSettings=join(fixture.root,"bench-alt.json");
      writeFileSync(alternative,policy.replace("revision: 1","revision: 2").replace("max_dispatches: 64","max_dispatches: 65"));
      writeFileSync(alternateSettings,JSON.stringify({...fixture.config,contract:"bench-alt.yaml"}));
      const native=command(fixture,["operator","--config",alternateSettings,"registry","profile"]);
      assert.equal(native.status,0,native.stderr);
      const other=JSON.parse(native.stdout);
      manage(fixture,["policy","add",alternative,revision++]);
      manage(fixture,["policy","validate",other.policy,revision++]);
      const preview=manage(fixture,["snapshot","preview",alternateSettings]);
      assert.equal(preview.compatible,true);
      manage(fixture,["snapshot","create",alternateSettings,revision++]);
      manage(fixture,["snapshot","activate",preview.proposed,revision++]);
      for(let n=0;n<total;n++){
        await measure("server_lookup",n,()=>assert.ok(manage(fixture,["server","inspect",profile.profile.servers.fixture]).record.validated));
        await measure("policy_lookup",n,()=>assert.equal(manage(fixture,["policy","inspect",profile.profile.policy]).source,policy));
        await measure("policy_compilation",n,()=>assert.equal(command(fixture,["contract","validate",policyPath]).status,0));
        await measure("compatibility_preview",n,()=>assert.equal(manage(fixture,["snapshot","preview",alternateSettings]).compatible,true));
        await measure("signed_activation",n,()=>manage(fixture,["snapshot","rollback",n%2===0?profile.digest:preview.proposed,revision++]));
      }
    }
    await client.close();
    const local=name=>join(fixture.root,name);
    for(const [action,name] of [["export","bundle.json"],["key","key.json"],["checkpoint","checkpoint.json"]]) {
      checked(fixture,["evidence",action,"--config",fixture.configPath,"--out",local(name)]);
    }
    const flags=["--bundle",local("bundle.json"),"--trusted-key",local("key.json"),"--checkpoint",local("checkpoint.json"),"--json"];
    for(let n=0;n<total;n++){
      await measure("anchored_verification",n,()=>assert.equal(checked(fixture,["evidence","verify",...flags]).coverage,"valid_checkpoint_anchored"));
      await measure("baseline_replay",n,()=>assert.equal(checked(fixture,["replay","baseline",...flags,"--contract",policyPath]).status,"matched"));
    }
    assert.deepEqual(allCounts(),[0,total,0]);
    rounds[`${enabled?"managed":"workflow"}_${round}`]=Object.fromEntries(Object.entries(values).map(([name,raw])=>[name,summarize(raw)]));
  }
  const result={source:commit,binary_sha256:createHash("sha256").update(readFileSync(binary)).digest("hex"),
    environment:{os:platform(),release:release(),arch:arch(),cpu:cpus()[0].model,node:process.version},
    warmups,samples,milliseconds:true,rounds};
  writeFileSync(path,JSON.stringify(result,null,2)+"\n",{flag:"wx"});
  t.diagnostic(JSON.stringify(Object.fromEntries(Object.entries(rounds).map(([group,metrics])=>[group,
    Object.fromEntries(Object.entries(metrics).map(([name,value])=>[name,[value.median_ms,value.p95_ms]]))]))));
});
