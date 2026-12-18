import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { managedFixture } from "./management.mjs";

const hash = path => createHash("sha256").update(readFileSync(path)).digest("hex");

export function contextFixture(t, { recovery = false } = {}) {
  const {fixture,allCounts} = managedFixture(t);
  const local = name => join(fixture.root,name);
  const wrappers = new Map();
  fixture.config.context_budget = 4;
  fixture.config.limits.startup_ms = 60_000;
  delete fixture.config.workflow;
  if (recovery) {
    const writer = fixture.config.upstreams.find(upstream => upstream.id === "fixture");
    writer.args = [writer.args[0], "package-recovery"];
    fixture.config.limits.request_ms = 8_000;
  }
  const binary = hash(fixture.config.upstreams[0].executable);
  for (const upstream of fixture.config.upstreams) {
    const entry = local(upstream.id+"-pinned.mjs");
    const implementation = upstream.args[0];
    const source = "import "+JSON.stringify(pathToFileURL(implementation).href)+";\n";
    writeFileSync(entry,source);
    wrappers.set(upstream.id,{entry,source});
    upstream.args=[entry,...upstream.args.slice(1)];
    upstream.integrity={kind:"script",sha256:binary,argument:0,entrypoint_sha256:hash(entry),inputs:[{path:implementation,sha256:hash(implementation)}]};
  }
  fixture.write();
  return {fixture,allCounts,wrappers};
}
