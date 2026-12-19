import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { waitFor } from "./harness.mjs";

const sdkFixture = fileURLToPath(new URL("./fixtures/http-server.mjs", import.meta.url));
const pythonFixture = fileURLToPath(new URL("./python_http.py", import.meta.url));
export const python = process.env.WRITWELL_M10_PYTHON;
export async function remote(fixture, name, mode, tls, port = 0) {
  const witness = join(fixture.root, name + "-effects.jsonl");
  const child = (mode === "python")
    ? spawn(python, [pythonFixture, "serve", witness], { stdio: ["ignore", "pipe", "pipe"] })
    : spawn(process.execPath, [sdkFixture, witness, mode, ...(tls ? [tls.certificate, tls.key, String(port)] : [])], {
      stdio: ["ignore", "pipe", "pipe"],
      env: tls ? {...process.env, M10_FIXTURE_TOKEN: tls.token} : process.env,
    });
  const ended = once(child, "exit");
  const stop = async () => { if (child.exitCode === null) child.kill(); await ended; };
  fixture.cleanup.push(stop);
  let ready = "";
  child.stdout.on("data", chunk => { ready += chunk.toString().replaceAll("\r", ""); });
  let errors = "";
  child.stderr.on("data", chunk => { errors += chunk; });
  await waitFor(() => /^[0-9]+\n$/.test(ready) || child.exitCode !== null, 10_000, "HTTP fixture did not report its bound address");
  assert.match(ready, /^[0-9]+\n$/, errors);
  return {
    port: Number(ready), stop,
    endpoint: (tls ? "https://m10.test:" : "http://127.0.0.1:") + Number(ready) + "/mcp",
    count: () => existsSync(witness) ? readFileSync(witness, "utf8").trim().split("\n").length : 0,
  };
}

export function tlsMaterial(fixture, label = "m10") {
  const local = name => join(fixture.root, label + name);
  const rootPem = local("m10-ca.pem");
  const rootKey = local("m10-ca-key.pem");
  const request = local("m10-server.csr");
  const certificate = local("m10-server.pem");
  const key = local("m10-server-key.pem");
  const extensions = local("m10-server.ext");
  writeFileSync(extensions, "basicConstraints=critical,CA:FALSE\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:m10.test\n");
  for (const args of [
    ["req", "-x509", "-newkey", "rsa:2048", "-noenc", "-days", "1", "-keyout", rootKey,
      "-out", rootPem, "-subj", "/CN=Writwell synthetic root", "-addext", "basicConstraints=critical,CA:TRUE",
      "-addext", "keyUsage=critical,keyCertSign,cRLSign"],
    ["req", "-new", "-newkey", "rsa:2048", "-noenc", "-keyout", key, "-out", request, "-subj", "/CN=m10.test"],
    ["x509", "-req", "-in", request, "-CA", rootPem, "-CAkey", rootKey, "-set_serial", "1", "-days", "1",
      "-extfile", extensions, "-out", certificate],
  ]) {
    const run = spawnSync("openssl", args, { timeout: 12_000, encoding: "utf8" });
    assert.equal(run.status, 0, run.error?.message ?? run.stderr);
  }
  return { certificate, key, ca: readFileSync(rootPem, "utf8"), token: randomBytes(32).toString("hex") };
}
