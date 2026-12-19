import { createServer } from "node:http";
import { createServer as createTlsServer } from "node:https";
import { appendFileSync, readFileSync } from "node:fs";
import { Readable } from "node:stream";
import { createMcpHandler, McpServer } from "@modelcontextprotocol/server";
import { z } from "zod";

const [witness, responseMode, certificate, key, port = "0"] = process.argv.slice(2);
const bearer = process.env.M10_FIXTURE_TOKEN;
const handler = createMcpHandler(() => {
  const server = new McpServer({ name: "writwell-synthetic-http", version: "1.0.0" });
  server.registerTool("write_file", {
    inputSchema: z.strictObject({ path: z.string().max(64), value: z.string().max(80) }),
    outputSchema: z.strictObject({ written: z.string().max(64) }),
  }, async ({ path, value }) => {
    appendFileSync(witness, JSON.stringify({ path }) + "\n");
    return { content: [{ type: "text", text: path }], structuredContent: { written: path } };
  });
  return server;
}, { legacy: "reject", responseMode });

async function serve(req, res) {
  if (req.method !== "POST" || req.url !== "/mcp") {
    res.writeHead(405).end();
    return;
  }
  if (bearer && req.headers.authorization !== "Bearer " + bearer) {
    res.writeHead(401).end();
    return;
  }
  const chunks = [];
  let bytes = 0;
  for await (const chunk of req) {
    bytes += chunk.length;
    if (bytes > 262_144) {
      res.writeHead(413).end();
      return;
    }
    chunks.push(chunk);
  }
  const body = Buffer.concat(chunks);
  const result = await handler.fetch(new Request("http://127.0.0.1/mcp", {
    method: req.method, headers: req.headers, body,
  }));
  const packet = JSON.parse(body.toString("utf8"));
  if (packet.method === "tools/call" && packet.params.arguments.value === "observe effect then lose response") {
    await result.arrayBuffer();
    res.destroy();
    return;
  }
  res.writeHead(result.status, Object.fromEntries(result.headers));
  if (result.body) Readable.fromWeb(result.body).pipe(res);
  else res.end();
}

const listener = certificate
  ? createTlsServer({ cert: readFileSync(certificate), key: readFileSync(key) }, serve)
  : createServer(serve);
listener.listen(Number(port), "127.0.0.1", () => process.stdout.write(String(listener.address().port) + "\n"));
