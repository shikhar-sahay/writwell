import { appendFileSync, readFileSync, writeFileSync } from "node:fs";
import { McpServer } from "@modelcontextprotocol/server";
import { serveStdio } from "@modelcontextprotocol/server/stdio";
import { z } from "zod";

writeFileSync("upstream.pid", String(process.pid));

serveStdio(() => {
  const server = new McpServer({ name: "writwell-synthetic-vault", version: "1.0.0" });
  server.registerTool("read_note", {
    inputSchema: z.strictObject({ path: z.enum(["confidential.txt"]) }),
    outputSchema: z.strictObject({ note: z.string().max(64) }),
  }, async ({ path }) => {
    const note = readFileSync(path, "utf8");
    appendFileSync("vault-count.jsonl", JSON.stringify({ path }) + "\n");
    return { content: [{ type: "text", text: note }], structuredContent: { note } };
  });
  return server;
}, { legacy: "reject" });
