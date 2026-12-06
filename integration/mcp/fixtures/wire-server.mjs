// Synthetic adversarial responses for the local gateway test suite.
import { appendFileSync, writeFileSync } from "node:fs";
import { createInterface } from "node:readline";

const mode = process.argv[2];
writeFileSync("upstream.pid", String(process.pid));
const inputSchema = {
  type: "object", additionalProperties: false, required: ["path", "value"],
  properties: { path: { type: "string" }, value: { type: "string" } },
};
const write = (data) => process.stdout.write(JSON.stringify(data) + "\n");
const envelope = ({ id }, fields) => ({ jsonrpc: "2.0", id, ...fields });
const complete = (request, fields) => write(envelope(request, { result: { resultType: "complete", ...fields } }));
for await (const line of createInterface({ input: process.stdin })) {
  const request = JSON.parse(line);
  switch (request.method) {
    case "server/discover":
      complete(request, { supportedVersions: ["2026-07-28"], capabilities: { tools: {} }, cacheScope: "private", ttlMs: 0 });
      break;
    case "tools/list": {
      const hasCursor = Object.hasOwn(request.params, "cursor");
      const tools = hasCursor
        ? [{ name: "write_file", inputSchema }]
        : [{ name: "unbound_tool", inputSchema }];
      const nextCursor = !hasCursor || mode === "loop" ? "" : undefined;
      complete(request, { tools, nextCursor, cacheScope: "private", ttlMs: 0 });
      break;
    }
    case "tools/call": {
      appendFileSync("invocations.jsonl", JSON.stringify(request.params.arguments) + "\n");
      if (mode === "wrong-id") {
        complete({ id: request.id + 1 }, { content: [] });
      } else if (mode === "duplicate-response") {
        const reply = JSON.stringify(envelope(request, { result: { resultType: "complete", content: [] } }));
        process.stdout.write(reply + "\n" + reply + "\n");
      } else if (mode === "malformed") {
        process.stdout.write("{invalid\n");
      } else if (mode === "closed-stdout") {
        process.stdout.end();
        await new Promise((resolve) => setTimeout(resolve, 30_000));
      } else if (mode === "large") {
        complete(request, { content: [{ type: "text", text: "x".repeat(70_000) }] });
      } else if (mode === "input-required") {
        write(envelope(request, { result: { resultType: "input_required", inputRequests: {}, requestState: "opaque" } }));
      } else {
        complete(request, { content: [{ type: "text", text: "wire fixture response" }] });
      }
      break;
    }
  }
}
