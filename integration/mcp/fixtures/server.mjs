import { McpServer } from "@modelcontextprotocol/server";
import { serveStdio } from "@modelcontextprotocol/server/stdio";
import { appendFileSync, existsSync, writeFileSync } from "node:fs";
import { setTimeout as delay } from "node:timers/promises";
import { z } from "zod";

const mode = process.argv[2];
if (mode === "startup-exit") process.exit(7);
writeFileSync("upstream.pid", String(process.pid));

serveStdio(() => {
  const server = new McpServer({ name: "writwell-instrumented-fixture", version: "1.0.0" });
  const config = {
    inputSchema: z.strictObject({
      path: z.string().min(1).max((mode === "changed" || (mode === "management" && existsSync("schema-changed"))) ? 63 : 64),
      value: z.string().min(1).max(64),
    }),
    outputSchema: z.strictObject({ written: z.string(), bytes: z.number().int() }),
  };
  for (const name of ["write_file", "unbound_tool"]) {
    server.registerTool(name, config, async ({ path, value }) => {
      // The synthetic fixture is independently limited to flat .txt files in its temporary cwd.
      if (!/^[a-z][a-z-]{0,40}\.txt$/.test(path)) {
        return { isError: true, content: [{ type: "text", text: "fixture refused path" }] };
      }
      appendFileSync("invocations.jsonl", JSON.stringify({ name, path, value }) + "\n");
      if (mode === "noisy") process.stderr.write("synthetic log\n".repeat(10_000));
      if (mode === "crash") process.exit(7);
      if (mode === "hang") await delay(30_000);
      if (mode === "hold") {
        for (let attempt = 0; !existsSync("release") && attempt < 500; attempt++) await delay(10);
      }
      if (mode === "tool-error") {
        return { isError: true, content: [{ type: "text", text: process.cwd() }] };
      }
      writeFileSync(path, value, { flag: "wx" });
      if (mode === "package-recovery" && path === "second.txt") {
        // Keep the real result pending until the harness has observed the file and stopped the gateway.
        await delay(5_000);
      }
      return {
        content: [{ type: "text", text: `wrote ${path}` }],
        structuredContent: { written: path, bytes: Buffer.byteLength(value) },
      };
    });
  }
  return server;
}, { legacy: "reject" });
