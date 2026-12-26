import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { readFileSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, test } from "@playwright/test";
import { binary, cli, connect, contract, initialize, operator, raw, request, setup, tool, waitFor, waitForHttpEndpoint } from "../harness.mjs";

import { lifecycle, readConfidential, workflowFixture, workflowId } from "../workflow.mjs";

import { contextFixture } from "../contexts.mjs";
import { remote } from "../http-fixture.mjs";
import { enroll, manage, managedFixture } from "../management.mjs";

const packaged = process.env.WRITWELL_PACKAGED_ACCEPTANCE === "1";
const assets = fileURLToPath(new URL("../../../frontend/dist", import.meta.url));
if (packaged) assert.ok(process.env.WRITWELL_BINARY, "packaged acceptance requires an extracted binary");

async function workstation(fixture, credential) {
  initialize(fixture);
  const child = spawn(binary, ["workstation", "serve", "--config", fixture.configPath,
    ...(packaged ? [] : ["--assets", assets]), ...(credential ? ["--scoped-credential", credential] : []), "--port", "0"], { cwd: fixture.root, stdio: ["ignore","pipe","pipe"] });
  let stdout = "";
  let stderr = "";
  child.stdout.setEncoding("utf8").on("data", (chunk) => { stdout += chunk; });
  child.stderr.setEncoding("utf8").on("data", (chunk) => { stderr += chunk; });
  const exited = once(child, "exit");
  fixture.cleanup.push(async () => { child.kill(); await exited; });
  await waitFor(() => /^One-use workstation code \(expires in 120 seconds\) [a-f0-9]{64}\s*$/m.test(stdout) || child.exitCode !== null);
  const origin = stdout.match(/^Workstation (http:\/\/127\.0\.0\.1:\d+)\s*$/m)?.[1];
  const code = stdout.match(/^One-use workstation code \(expires in 120 seconds\) ([a-f0-9]{64})\s*$/m)?.[1];
  assert.ok(origin && code, stderr || "workstation failed to start");
  return { origin, code };
}

async function download(page, name) {
  const [file] = await Promise.all([page.waitForEvent("download"), page.getByRole("link", { name }).click()]);
  return readFileSync(await file.path(), "utf8");
}

function sorted(value) {
  if (Array.isArray(value)) return value.map(sorted);
  if (value && typeof value === "object") return Object.fromEntries(Object.keys(value).sort().map((key) => [key,sorted(value[key])]));
  return value;
}

function hash(domain, value) {
  return createHash("sha256").update(domain).update(Buffer.from([0])).update(JSON.stringify(sorted(value))).digest("hex");
}

function shortened(text) {
  const bundle = JSON.parse(text);
  bundle.receipts.pop();
  const last = bundle.receipts.at(-1);
  bundle.manifest.head = { sequence:last.body.sequence,commitment:hash("writwell.evidence.link.v1",last) };
  bundle.manifest_commitment = hash("writwell.evidence.manifest.v1",bundle.manifest);
  return JSON.stringify(bundle);
}

async function dashboard(page, name) {
  await page.getByRole("navigation", { name:"Workstation navigation" }).getByRole("link", { name, exact:true }).click();
  return page.locator("main");
}

async function capture(page, info, name) {
  await page.screenshot({ path:info.outputPath(name + ".png"), fullPage:false, animations:"disabled" });
}

async function fits(page, width, height) {
  await page.setViewportSize({ width,height });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
}

const approvalPolicy = contract.replace("max_dispatches: 1", "max_dispatches: 3");

test("authenticated browser workflows use the real gateway and offline engines", async ({ page, context }, info) => {
  const cleanup = [];
  const fixture = setup({ after: (fn) => cleanup.push(fn) }, { contract:approvalPolicy, captureReplay:true, mode:packaged ? "package-recovery" : "normal",
    change: packaged ? (config) => { config.limits.request_ms = 8_000; } : undefined });
  try {
    let live = await connect(null, fixture);
    const web = await workstation(fixture);
    const unauthorized = await context.request.get(web.origin + "/api/v1/runtime");
    expect(unauthorized.status()).toBe(401);
    expect((await context.request.get(web.origin + "/api/v1/events")).status()).toBe(401);
    const unsupported = await context.request.get(web.origin + "/api/v2/runtime");
    expect(unsupported.status()).toBe(501);
    expect((await unsupported.json()).error.code).toBe("unsupported");
    expect((await context.request.get(web.origin + "/api/v1/runtime", {headers:{Host:"untrusted.invalid"}})).status()).toBe(403);
    expect((await context.request.get(web.origin + "/api/v1/runtime", {headers:{Origin:"http://untrusted.invalid"}})).status()).toBe(403);
    await page.goto(web.origin + "/overview");
    await expect(page.getByRole("heading",{ name:"Connect as operator" })).toBeVisible();
    await page.keyboard.press("Tab");
    await expect(page.getByRole("link",{name:"Skip to main content"})).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(page.locator("main")).toBeFocused();
    await capture(page, info, "00-sign-in");
    await page.getByLabel("Workstation code").fill(web.code);
    await page.getByRole("button", {name:"Connect workstation"}).click();
    await expect(page.getByRole("heading", {name:"Overview", exact:true})).toBeVisible();
    await expect(page.getByRole("heading",{name:"Runtime health"})).toBeVisible();
    expect((await context.request.post(web.origin + "/api/v1/auth/bootstrap", {headers:{Origin:web.origin}, data:{code:web.code}})).status()).toBe(401);
    const auth = await (await context.request.get(web.origin + "/api/v1/auth")).json();
    const headers = { Origin:web.origin, "X-Writwell-CSRF":auth.csrf };
    await context.tracing.start({ screenshots:true,snapshots:true,sources:false });
    expect((await context.request.post(web.origin + "/api/v1/auth/logout",{headers:{Origin:web.origin},data:{}})).status()).toBe(403);
    expect((await context.request.post(web.origin + "/api/v1/jobs",{headers:{...headers,Origin:"http://untrusted.invalid"},data:{}})).status()).toBe(403);

    await dashboard(page,"Approvals");
    await expect(page.getByText("No approval requests yet. Requests that require review appear here.")).toBeVisible();
    await capture(page, info, "00-empty-approvals");
    await dashboard(page,"Overview");
    await test.step("observe allowed and denied operations", async () => {
      const allowed = await tool(live.client,"write_note","allowed.txt","synthetic browser approval workflow");
      expect(allowed.structuredContent.written).toBe("allowed.txt");
      expect(fixture.invocations()).toHaveLength(1);
      await assert.rejects(tool(live.client,"write_note","denied.txt"), (error) => error.code === -32030);
      expect(fixture.invocations()).toHaveLength(1);
      expect(fixture.exists("denied.txt")).toBe(false);
      await expect(page.getByRole("table",{name:"Security activity"}).getByText("denied",{exact:true})).toBeVisible();
      await capture(page, info, "01-overview");
      await dashboard(page,"Live Sessions");
      await page.getByRole("link",{name:"integration",exact:true}).click();
      await expect(page.getByRole("heading",{name:"Security context"})).toBeVisible();
      await expect(page.getByRole("table",{name:"Persistent request ledger"}).getByText("explicit deny")).toBeVisible();
      await expect(page.getByText("confidential",{exact:true}).first()).toBeVisible();
      await assert.rejects(tool(live.client,"export_note","export.txt"), (error) => error.code === -32030);
      expect(fixture.exists("export.txt")).toBe(false);
      expect(fixture.invocations()).toHaveLength(1);
      await capture(page, info, "02-session");
    });

    await test.step("review an exact request and consume one grant", async () => {
      let id;
      const payload = "browser approved fixture";
      await assert.rejects(tool(live.client,"write_note","approval.txt",payload), (error) => {
        id = error.data?.challenge;
        return error.code === -32031 && typeof id === "string";
      });
      expect(fixture.invocations()).toHaveLength(1);
      await dashboard(page,"Approvals");
      await page.getByRole("link", {name:id,exact:true}).click();
      await expect(page.getByRole("heading",{name:"Review approval"})).toBeVisible();
      await expect(page.getByText("approval.txt",{exact:true})).toBeVisible();
      const original = await (await context.request.get(web.origin + "/api/v1/approvals/" + id)).json();
      const review = { action:"approve", confirmation:"APPROVE " + id, digest:original.digest, revision:original.session_revision };
      expect((await context.request.post(web.origin + "/api/v1/approvals/" + id + "/review",
        {headers,data:{...review,revision:review.revision+1}})).status()).toBe(409);
      expect((await context.request.post(web.origin + "/api/v1/approvals/" + id + "/review",
        {headers,data:{...review,digest:"0".repeat(64)}})).status()).toBe(409);
      await capture(page, info, "03-approval");
      await page.getByRole("button",{name:"Approve request"}).click();
      const dialog = page.getByRole("dialog");
      await expect(dialog).toBeVisible();
      await expect(dialog.getByRole("button",{name:"Confirm decision"})).toBeDisabled();
      await capture(page, info, "03-approval-confirmation");
      await dialog.getByLabel("Confirmation phrase").fill("APPROVE " + id);
      await dialog.getByRole("button",{name:"Confirm decision"}).click();
      await expect(dialog).not.toBeVisible();
      await expect(page.locator(".approval-strip")).toContainText("approved");
      expect(fixture.invocations()).toHaveLength(1);
      const resubmitted = await tool(live.client,"write_note","approval.txt",payload);
      expect(resubmitted.structuredContent.written).toBe("approval.txt");
      expect(fixture.output("approval.txt")).toBe(payload);
      expect(fixture.invocations()).toHaveLength(2);
      await expect(page.locator(".approval-strip")).toContainText("consumed");
      await assert.rejects(tool(live.client,"write_note","approval.txt",payload), (error) => error.code === -32030);
      expect(fixture.invocations()).toHaveLength(2);
    });

    await test.step("inspect active policy and validate a draft", async () => {
      await dashboard(page,"Contracts");
      await expect(page.getByRole("heading",{name:"Active contract"})).toBeVisible();
      await capture(page, info, "04-contract");
      await page.getByRole("link",{name:"Validate contract"}).click();
      await page.getByLabel("Contract source",{exact:true}).fill("invalid: [");
      await page.getByRole("button",{name:"Validate draft"}).click();
      await expect(page.getByRole("heading",{name:"Compiler result"})).toBeVisible();
      await expect(page.getByRole("alert")).toBeVisible();
      await capture(page, info, "04-contract-invalid");
      await page.getByLabel("Contract source",{exact:true}).fill(approvalPolicy);
      await page.getByRole("button",{name:"Validate draft"}).click();
      await expect(page.getByRole("table",{name:"Compiled rules"})).toBeVisible();
    });

    await test.step("show real recovered uncertainty without redispatch", async () => {
      await live.client.close();
      const interrupted = raw(null, fixture, packaged ? undefined : "observed");
      interrupted.send(request("ready","server/discover"));
      expect((await interrupted.next()).id).toBe("ready");
      interrupted.send(request("interrupted","tools/call",{name:"write_note",arguments:{path:"second.txt",value:"isolated interrupted write"}}));
      await waitFor(() => packaged
        ? fixture.exists("second.txt") && fixture.output("second.txt") === "isolated interrupted write"
        : fixture.exists("checkpoint"));
      expect(fixture.output("second.txt")).toBe("isolated interrupted write");
      expect(fixture.invocations()).toHaveLength(3);
      expect(interrupted.child.kill("SIGKILL")).toBe(true);
      await interrupted.exited;
      live = await connect(null, fixture);
      await dashboard(page,"Overview");
      await expect(page.getByRole("table",{name:"Security activity"}).getByText("recovered unknown",{exact:true})).toBeVisible();
      expect(fixture.invocations()).toHaveLength(3);
    });

    let bundle, key, anchor;
    await test.step("export and independently verify signed evidence", async () => {
      await dashboard(page,"Evidence");
      await expect(page.getByRole("heading",{name:"Current chain"})).toBeVisible();
      const filtered = await context.request.get(web.origin + "/api/v1/evidence/receipts?session=integration&verdict=deny");
      expect(filtered.ok()).toBe(true);
      const filteredReceipts = (await filtered.json()).receipts;
      expect(filteredReceipts.length).toBeGreaterThan(0);
      expect(filteredReceipts.every((receipt) => receipt.event.verdict === "deny")).toBe(true);
      const invalidPage = await context.request.get(web.origin + "/api/v1/evidence/receipts?after=7&through=6");
      expect(invalidPage.status()).toBe(400);
      expect((await invalidPage.json()).error.code).toBe("invalid_input");
      expect((await context.request.get(web.origin + "/api/v1/evidence/private-key")).status()).toBe(404);
      await page.getByRole("link",{name:"#1",exact:true}).click();
      await expect(page.getByRole("heading",{name:"Receipt 1"})).toBeVisible();
      await capture(page, info, "05-evidence");
      await page.getByRole("link",{name:"Back to evidence"}).click();
      bundle = await download(page,"Export evidence bundle");
      console.log(`Browser exported ${JSON.parse(bundle).receipts.length} signed receipts.`);
      key = await download(page,"Export public key");
      anchor = await download(page,"Export checkpoint");
      if (packaged) {
        await live.client.close();
        await expect(page.locator(".account .badge")).toHaveText("disconnected");
      }
      await page.getByRole("link",{name:"Verify evidence",exact:true}).click();
      const verify = async (input, signingKey, checkpoint, coverage) => {
        await page.getByLabel("Evidence bundle JSON",{exact:true}).fill(input);
        await page.getByLabel("Trusted public key JSON",{exact:true}).fill(signingKey);
        await page.getByLabel("Trusted checkpoint JSON (optional)",{exact:true}).fill(checkpoint);
        await page.getByRole("button",{name:"Verify bundle"}).click();
        await expect(page.locator("section.panel").filter({has:page.getByRole("heading",{name:"Verification result"})}).locator(".badge")).toHaveText(coverage);
      };
      await verify(bundle,key,anchor,"valid checkpoint anchored");
      const changed = JSON.parse(bundle);
      changed.receipts[2].event.reason = "default_deny";
      await page.getByLabel("Evidence bundle JSON",{exact:true}).fill(JSON.stringify(changed));
      await page.getByRole("button",{name:"Verify bundle"}).click();
      await expect(page.getByRole("alert")).toContainText(/signature/i);
      await page.getByRole("heading",{name:"Verification result"}).scrollIntoViewIfNeeded();
      await capture(page, info, "05-evidence-invalid");
      const wrong = JSON.parse(key);
      wrong.public_key = "0".repeat(64);
      await verify(bundle,JSON.stringify(wrong),anchor,"invalid");
      const prefix = shortened(bundle);
      await verify(prefix,key,"","valid unanchored");
      await verify(prefix,key,anchor,"valid prefix incomplete checkpoint");
    });

    await test.step("replay original and alternative contracts without tool calls", async () => {
      await dashboard(page,"Replay Lab");
      await page.getByLabel("Evidence bundle JSON",{exact:true}).fill(bundle);
      await page.getByLabel("Trusted public key JSON",{exact:true}).fill(key);
      await page.getByLabel("Contract YAML",{exact:true}).fill(approvalPolicy);
      await page.getByRole("button",{name:"Run replay"}).click();
      await expect(page.getByRole("table",{name:"Decision comparison"})).toBeVisible();
      await expect(page.getByText("matched",{exact:true})).toBeVisible();
      expect(await page.getByRole("table",{name:"Decision comparison"}).locator("tbody tr").count()).toBe(7);
      const stricter = approvalPolicy.replace("denials:\n","denials:\n  - {server: fixture, tool: write_file, action: write, resource: allowed.txt}\n");
      await page.getByLabel("Replay mode").selectOption("sequential");
      await page.getByLabel("Contract YAML",{exact:true}).fill(stricter);
      await page.getByRole("button",{name:"Run replay"}).click();
      await expect(page.getByText("Receipt 3",{exact:true})).toBeVisible();
      await expect(page.getByText("hypothetical continuation").first()).toBeVisible();
      expect(fixture.invocations()).toHaveLength(3);
      await page.getByRole("heading",{name:"Replay result"}).scrollIntoViewIfNeeded();
      await capture(page, info, "06-replay");
    });

    await test.step("discover and reproduce a counterexample, then hit bounds", async () => {
      await dashboard(page,"Verification");
      await page.getByRole("button",{name:"Load restrictive example"}).click();
      await page.getByRole("button",{name:"Run bounded check"}).click();
      await expect(page.getByText(/no counterexample within bounds|exhaustive for declared finite model/).first()).toBeVisible();
      const panel = page.locator("section.panel").filter({has:page.getByRole("heading",{name:"Verification result"})});
      console.log("Restrictive scenario: " + (await panel.locator("dl").innerText()).replaceAll("\n"," "));
      let releaseExample;
      const exampleReady = new Promise((resolve) => { releaseExample = resolve; });
      await page.route("**/api/v1/verification/example", async (route) => {
        await exampleReady;
        await route.continue();
      }, { times: 1 });
      const run = page.getByRole("button",{name:"Run bounded check"});
      try {
        await page.getByRole("button",{name:"Load insecure example"}).click();
        await expect(run).toBeDisabled();
        await expect(page.getByText("Loading verification example…")).toBeVisible();
      } finally {
        releaseExample();
      }
      await run.click();
      await expect(page.getByRole("heading",{name:"Counterexample",exact:true})).toBeVisible();
      await expect(page.getByText("Violating state",{exact:true})).toBeVisible();
      await expect(page.locator(".counter-steps .violation").getByText("export.txt",{exact:true})).toBeVisible();
      await page.getByRole("heading",{name:"Counterexample",exact:true}).scrollIntoViewIfNeeded();
      await capture(page, info, "07-counterexample");
      const resultData = await page.locator("section.panel").filter({has:page.getByRole("heading",{name:"Verification result"})}).locator("dl").innerText();
      console.log("Insecure scenario: " + resultData.replaceAll("\n"," "));
      await page.getByRole("button",{name:"Reproduce counterexample",exact:true}).click();
      await expect(page.getByText("reproduced",{exact:true}).first()).toBeVisible();
      await page.getByLabel("Maximum states").fill("1");
      await page.getByRole("button",{name:"Run bounded check"}).click();
      await expect(page.getByText("inconclusive resource limit",{exact:true}).first()).toBeVisible();
      await page.getByRole("heading",{name:"Verification result"}).scrollIntoViewIfNeeded();
      await capture(page, info, "07-inconclusive");
      expect(fixture.invocations()).toHaveLength(3);
    });

    await test.step("disconnect, reconnect, inspect responsive widths, and log out", async () => {
      await dashboard(page,"Settings");
      await expect(page.getByRole("heading",{name:"Operator session"})).toBeVisible();
      await capture(page, info, "08-settings");
      await page.getByLabel("Use compact sidebar").check();
      await page.reload();
      await expect(page.getByLabel("Use compact sidebar")).toBeChecked();
      await page.getByLabel("Use compact sidebar").uncheck();
      if (!packaged) await live.client.close();
      await expect(page.locator(".account .badge")).toHaveText("disconnected");
      const restarted = await connect(null,fixture);
      await expect(page.locator(".account .badge")).toHaveText("connected");
      const current = await (await context.request.get(web.origin + "/api/v1/runtime")).json();
      expect(current.latest.session.consumed).toBe(3);
      expect(fixture.invocations()).toHaveLength(3);
      await fits(page,1280,800);
      await capture(page, info, "08-settings-laptop");
      await fits(page,1024,768);
      await capture(page, info, "08-settings-compact");
      await fits(page,390,844);
      await page.getByRole("button",{name:"Toggle navigation"}).click();
      await dashboard(page,"Overview");
      await expect(page.getByRole("heading",{name:"Overview",exact:true})).toBeVisible();
      await capture(page, info, "09-mobile");
      await fits(page,390,844);
      await page.getByRole("button",{name:"Sign out",exact:true}).click();
      await expect(page.getByRole("heading",{name:"Connect as operator"})).toBeVisible();
      expect((await context.request.get(web.origin + "/api/v1/runtime")).status()).toBe(401);
      await restarted.client.close();
    });
    await context.tracing.stop();
    console.log("Real browser acceptance observed three upstream calls before and after all offline analysis.");
  } catch (error) {
    await context.tracing.stop({path:info.outputPath("trace.zip")}).catch(() => {});
    throw error;
  } finally {
    for (const after of cleanup.reverse()) await after();
  }
});

test("commitments-only replay reports missing inputs after gateway shutdown", async ({ page }, info) => {
  const cleanup = [];
  const fixture = setup({ after: (fn) => cleanup.push(fn) }, { contract:approvalPolicy });
  try {
    const live = await connect(null, fixture);
    const web = await workstation(fixture);
    await page.goto(web.origin + "/evidence");
    await page.getByLabel("Workstation code").fill(web.code);
    await page.getByRole("button",{name:"Connect workstation"}).click();
    await expect(page.getByRole("heading",{name:"Current chain"})).toBeVisible();
    await tool(live.client,"write_note","allowed.txt","isolated capture-disabled check");
    expect(fixture.invocations()).toHaveLength(1);
    const bundle = await download(page,"Export evidence bundle");
    const key = await download(page,"Export public key");
    const checkpoint = await download(page,"Export checkpoint");
    await live.client.close();
    await expect(page.locator(".account .badge")).toHaveText("disconnected");
    await dashboard(page,"Replay Lab");
    await page.getByLabel("Evidence bundle JSON",{exact:true}).fill(bundle);
    await page.getByLabel("Trusted public key JSON",{exact:true}).fill(key);
    await page.getByLabel("Trusted checkpoint JSON (optional)",{exact:true}).fill(checkpoint);
    await page.getByLabel("Contract YAML",{exact:true}).fill(approvalPolicy);
    await page.getByRole("button",{name:"Run replay"}).click();
    await expect(page.getByText("missing authorization metadata",{exact:true})).toBeVisible();
    await expect(page.getByText("inconclusive",{exact:true})).toBeVisible();
    expect(fixture.invocations()).toHaveLength(1);
    await page.getByRole("heading",{name:"Replay result"}).scrollIntoViewIfNeeded();
    await capture(page,info,"10-replay-missing-metadata");
  } finally {
    for (const after of cleanup.reverse()) await after();
  }
});

test("authenticated workflow page controls the durable gateway lifecycle", async ({ page, context }) => {
  const cleanup = [];
  const { fixture, counts } = workflowFixture({ after: (fn) => cleanup.push(fn) });
  try {
    const { client } = await connect(null, fixture);
    const web = await workstation(fixture);
    const url = web.origin + "/api/v1/workflow/" + workflowId + "/transition";
    expect((await context.request.post(url, { headers: { Origin: web.origin }, data: { action: "create", revision: 0 } })).status()).toBe(401);
    await page.goto(web.origin + "/workflow");
    await page.getByLabel("Workstation code").fill(web.code);
    await page.getByRole("button", { name: "Connect workstation" }).click();
    const create = page.getByRole("button", { name: "Create workflow", exact: true });
    await expect(create).toBeVisible();
    const auth = await (await context.request.get(web.origin + "/api/v1/auth")).json();
    const headers = { Origin: web.origin, "X-Writwell-CSRF": auth.csrf };
    expect((await context.request.post(url, { headers: { Origin: web.origin }, data: { action: "create", revision: 0 } })).status()).toBe(403);
    await create.focus();
    await page.keyboard.press("Enter");
    await page.getByRole("button", { name: "Activate workflow", exact: true }).click();
    await expect(page.getByRole("button", { name: "Pause workflow", exact: true })).toBeVisible();
    expect((await context.request.post(url, { headers, data: { action: "pause", revision: 1 } })).status()).toBe(409);
    expect((await readConfidential(client)).structuredContent.note).toBe("synthetic confidential fixture");
    await assert.rejects(tool(client, "export_note", "export.txt"), (error) => error.code === -32030);
    const history = page.getByRole("table", { name: "Recent workflow requests" });
    await expect(history.getByText("confidential.txt", { exact: true })).toBeVisible();
    await expect(history.getByText("insufficient clearance")).toBeVisible();
    await expect(page.getByText("introduced confidential or restricted influence", { exact: false })).toBeVisible();
    expect(counts()).toEqual([1, 0]);
    await page.getByRole("button", { name: "Pause workflow", exact: true }).click();
    await expect(page.getByRole("button", { name: "Resume workflow", exact: true })).toBeVisible();
    await assert.rejects(tool(client, "write_note", "allowed.txt"), (error) => error.code === -32032);
    await page.getByRole("button", { name: "Resume workflow", exact: true }).click();
    await expect(page.getByRole("button", { name: "Pause workflow", exact: true })).toBeVisible();
    await fits(page, 390, 850);
    await page.getByRole("button", { name: "Terminate workflow", exact: true }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog.getByRole("button", { name: "Confirm decision" })).toBeDisabled();
    await dialog.getByLabel("Confirmation phrase").fill("TERMINATE " + workflowId);
    await dialog.getByRole("button", { name: "Confirm decision" }).click();
    await expect(dialog).not.toBeVisible();
    await expect(page.getByText("terminated", { exact: true })).toBeVisible();
    await assert.rejects(tool(client, "write_note", "allowed.txt"), (error) => error.code === -32032);
    expect(counts()).toEqual([1, 0]);
  } finally {
    for (const dispose of cleanup.reverse()) await dispose();
  }
});

test("authenticated management workstation uses the committed registry and signed evidence", async ({ page, context }) => {
  const cleanup=[];
  const {fixture,allCounts,secondContract}=managedFixture({after:(fn)=>cleanup.push(fn)});
  try {
    const {client}=await connect(null,fixture);
    const web=await workstation(fixture);
    const endpoint=web.origin+"/api/v1/management";
    expect((await context.request.get(endpoint)).status()).toBe(401);
    await page.goto(web.origin+"/management");
    await page.getByLabel("Workstation code").fill(web.code);
    await page.getByRole("button",{name:"Connect workstation"}).click();
    await expect(page.getByRole("heading",{name:"Management",exact:true})).toBeVisible();
    const auth=await (await context.request.get(web.origin+"/api/v1/auth")).json();
    const headers={Origin:web.origin,"X-Writwell-CSRF":auth.csrf};
    expect((await context.request.post(endpoint+"/change",{headers:{Origin:web.origin},data:{}})).status()).toBe(403);
    let revision=0;
    manage(fixture,["server","admit","fixture",revision++]);
    await expect(page.getByText("Management revision",{exact:true}).locator("xpath=following-sibling::dd")).toHaveText("1");
    await page.locator("summary").filter({hasText:/^fixture /}).click();
    await page.getByRole("button",{name:"Validate fixture",exact:true}).focus();
    await page.keyboard.press("Enter");
    await expect(page.getByRole("heading",{name:"Management result"})).toBeVisible();
    revision++;
    manage(fixture,["server","state","fixture","enabled",revision++]);
    for(const server of ["mirror","vault"]){
      manage(fixture,["server","admit",server,revision++]);
      manage(fixture,["server","validate",server,revision++]);
      manage(fixture,["server","state",server,"enabled",revision++]);
    }
    const profile=manage(fixture,["profile"]);
    const selectCommitted=async (target) => {
      await expect.poll(async()=> {
        const observed=await (await context.request.get(endpoint)).json();
        return observed.registry?.revision;
      }).toBe(target);
      await expect(page.getByText("Management revision",{exact:true}).locator("xpath=following-sibling::dd")).toHaveText(String(target));
    };
    const primary=readFileSync(join(fixture.root,"contract.yaml"),"utf8");
    await selectCommitted(revision);
    await page.getByLabel("Policy source").fill(primary);
    await expect.poll(async()=>await page.getByRole("button",{name:"Compile and admit policy"}).isEnabled()).toBe(true);
    await page.getByRole("button",{name:"Compile and admit policy"}).click();
    await selectCommitted(++revision);
    await page.locator("summary").filter({hasText:/revision 1/}).click();
    await page.getByRole("button",{name:"Validate policy 1"}).click();
    await selectCommitted(++revision);
    await page.getByLabel("Policy source").fill(readFileSync(secondContract,"utf8"));
    await page.getByRole("button",{name:"Compile and admit policy"}).click();
    await selectCommitted(++revision);
    await page.locator("summary").filter({hasText:/revision 2/}).click();
    await page.getByRole("button",{name:"Validate policy 2"}).click();
    await selectCommitted(++revision);
    const rows=(await (await context.request.get(endpoint)).json()).registry.policies;
    const alternate=Object.keys(rows).find(key=>key!==profile.policy);
    await page.getByLabel("Original policy").selectOption(profile.policy);
    await page.getByLabel("Alternative policy").selectOption(alternate);
    await page.getByRole("button",{name:"Compare policies"}).click();
    await expect(page.getByRole("heading",{name:"Management result"})).toBeVisible();
    await page.getByRole("button",{name:"Preview impact"}).click();
    await expect(page.getByRole("heading",{name:"Management result"})).toBeVisible();
    const preview=await (await context.request.post(endpoint+"/preview",{headers,data:profile})).json();
    expect(preview.compatible).toBe(true);
    await page.getByRole("button",{name:"Record snapshot"}).click();
    await selectCommitted(++revision);
    const digest=preview.proposed;
    const activation={revision:revision-1,change:{operation:"activate",digest,rollback:false},confirmation:"ACTIVATE "+digest};
    expect((await context.request.post(endpoint+"/change",{headers,data:activation})).status()).toBe(409);
    await page.locator("summary").filter({hasText:digest.slice(0,12)}).click();
    await page.getByRole("button",{name:"Activate snapshot"}).click();
    let dialog=page.getByRole("dialog");
    await dialog.getByLabel("Confirmation phrase").fill("ACTIVATE "+digest);
    await dialog.getByRole("button",{name:"Confirm decision"}).click();
    await expect(dialog).not.toBeVisible();
    await selectCommitted(++revision);
    await page.getByRole("button",{name:"Bind this context"}).click();
    dialog=page.getByRole("dialog");
    await dialog.getByLabel("Confirmation phrase").fill("BIND "+digest);
    await dialog.getByRole("button",{name:"Confirm decision"}).click();
    await expect(dialog).not.toBeVisible();
    await selectCommitted(++revision);
    lifecycle(fixture,"create",0);
    lifecycle(fixture,"activate",1);
    await tool(client,"write_note","allowed.txt");

    await page.getByLabel("Effective policy").selectOption(alternate);
    const proposal = await (await context.request.post(endpoint+"/preview",{
      headers,data:{...profile,policy:alternate},
    })).json();
    expect(proposal.compatible).toBe(true);
    expect(proposal.bound_unchanged).toBe(digest);
    await page.getByRole("button",{name:"Record snapshot"}).click();
    await selectCommitted(++revision);
    const activateAlternative = page.locator("details").filter({
      has:page.locator("summary").filter({hasText:proposal.proposed.slice(0,12)}),
    });
    await activateAlternative.locator("summary").click();
    await activateAlternative.getByRole("button",{name:"Activate snapshot"}).click();
    dialog=page.getByRole("dialog");
    await dialog.getByLabel("Confirmation phrase").fill("ACTIVATE "+proposal.proposed);
    await dialog.getByRole("button",{name:"Confirm decision"}).click();
    await expect(dialog).not.toBeVisible();
    await selectCommitted(++revision);
    const changed = (await (await context.request.get(endpoint)).json()).registry;
    expect(changed.default).toBe(proposal.proposed);
    expect(changed.bound).toBe(digest);

    const original = page.locator("details").filter({
      has:page.locator("summary").filter({hasText:digest.slice(0,12)}),
    });
    if (!(await original.evaluate(details=>details.open))) await original.locator("summary").click();
    await original.getByRole("button",{name:"Rollback snapshot"}).click();
    dialog=page.getByRole("dialog");
    await dialog.getByLabel("Confirmation phrase").fill("ROLLBACK "+digest);
    await dialog.getByRole("button",{name:"Confirm decision"}).click();
    await expect(dialog).not.toBeVisible();
    await selectCommitted(++revision);
    expect((await (await context.request.get(endpoint)).json()).registry.default).toBe(digest);
    expect(JSON.parse(operator(fixture,["workflows","inspect"]).stdout).consumed).toBe(1);

    await page.getByRole("button",{name:"Disable fixture"}).click();
    dialog=page.getByRole("dialog");
    await expect(dialog.getByRole("button",{name:"Confirm decision"})).toBeDisabled();
    await dialog.getByLabel("Confirmation phrase").fill("DISABLE fixture");
    await dialog.getByRole("button",{name:"Confirm decision"}).click();
    await expect(dialog).not.toBeVisible();
    await selectCommitted(++revision);
    await assert.rejects(tool(client,"write_note","second.txt"),error=>error.code===-32032);
    expect(allCounts()).toEqual([0,1,0]);
    await fits(page,390,850);
    await page.getByRole("link",{name:"Inspect workflow",exact:true}).click();
    await expect(page.getByText("Bound snapshot",{exact:true})).toBeVisible();
    const bundle=await (await context.request.get(web.origin+"/api/v1/evidence/bundle")).text();
    const key=await (await context.request.get(web.origin+"/api/v1/evidence/key")).text();
    const checkpoint=await (await context.request.get(web.origin+"/api/v1/evidence/checkpoint")).text();
    await page.goto(web.origin+"/evidence/verify");
    await page.getByLabel("Evidence bundle JSON",{exact:true}).fill(bundle);
    await page.getByLabel("Trusted public key JSON",{exact:true}).fill(key);
    await page.getByLabel("Trusted checkpoint JSON (optional)",{exact:true}).fill(checkpoint);
    await page.getByRole("button",{name:"Verify bundle",exact:true}).click();
    await expect(page.getByText("valid checkpoint anchored",{exact:true}).first()).toBeVisible();
    await page.getByRole("button",{name:"Sign out",exact:true}).click();
    await expect(page.getByRole("heading",{name:"Connect as operator"})).toBeVisible();
    expect(allCounts()).toEqual([0,1,0]);
  } finally {
    for(const dispose of cleanup.reverse()) await dispose();
  }
});

test("scoped browser approval is real, revision-bound and revoked with its login", async ({ browser, page, context }) => {
  const cleanup = [];
  const { fixture, allCounts } = contextFixture({ after: action => cleanup.push(action) });
  try {
    const peer = raw(null, fixture);
    peer.send(request("start", "server/discover"));
    expect((await peer.next()).result).toBeTruthy();
    const { digest } = enroll(fixture);
    const local = name => join(fixture.root, name);
    let revision = 0;
    const expiry = Math.floor(Date.now() / 1000) + 220;
    function control(args) {
      const result = operator(fixture, ["contexts", ...args.map(String)]);
      assert.equal(result.status, 0, result.stderr);
      return JSON.parse(result.stdout);
    }
    function amend(change) {
      const file = local("browser-change.json");
      writeFileSync(file, JSON.stringify(change));
      expect(control(["apply", revision, file, "--confirm"]).revision).toBe(++revision);
    }
    for (const id of ["browser-visible", "browser-hidden"]) {
      expect(control(["create-session", id, digest, 4, expiry, revision, local(id)]).revision).toBe(++revision);
      amend({ action:"set_session", id, status:"active" });
    }
    amend({ action:"set_principal", id:"browser-reviewer", role:"security_operator", sessions:["browser-visible"] });
    const credential = local("browser-login");
    const login = control(["open-login", "browser-reviewer", expiry, revision++, credential]).login;
    amend({ action:"set_principal", id:"browser-auditor", role:"auditor", sessions:["browser-hidden"] });
    const auditCredential=local("browser-audit-login");
    control(["open-login","browser-auditor",expiry,revision++,auditCredential]);
    const ownerWeb=await workstation(fixture);
    const auditWeb=await workstation(fixture,auditCredential);
    for (const [web, visible, hidden, owner] of [
      [ownerWeb, "browser-visible", null, true],
      [auditWeb, "browser-hidden", "browser-visible", false],
    ]) {
      const isolated=await browser.newContext();
      try {
        const operatorPage=await isolated.newPage();
        await operatorPage.goto(web.origin+"/contexts");
        await operatorPage.getByLabel("Workstation code").fill(web.code);
        await operatorPage.getByRole("button",{name:"Connect workstation"}).click();
        await expect(operatorPage.locator("summary").filter({hasText:visible})).toBeVisible();
        if (hidden) await expect(operatorPage.getByText(hidden,{exact:true})).toHaveCount(0);
        await expect(operatorPage.getByRole("button",{name:"Assign authority"})).toHaveCount(owner?1:0);
        const endpoint=web.origin+"/api/v1/contexts";
        const output=await (await isolated.request.get(endpoint)).json();
        expect(output.evidence_head===null).toBe(!owner);
        if(owner) expect(output.sessions).toHaveLength(2);
        else {
          expect(output.sessions.map(row=>row.id)).toEqual(["browser-hidden"]);
          const auth=await (await isolated.request.get(web.origin+"/api/v1/auth")).json();
          expect((await isolated.request.post(endpoint,{
            headers:{Origin:web.origin,"X-Writwell-CSRF":auth.csrf},
            data:{revision,change:{action:"set_session",id:"browser-hidden",status:"revoked"},confirmation:"SESSION browser-hidden"},
          })).status()).toBe(409);
        }
        await operatorPage.getByRole("button",{name:"Sign out"}).click();
        await expect(operatorPage.getByRole("heading",{name:"Connect as operator"})).toBeVisible();
      } finally { await isolated.close(); }
    }
    const web = await workstation(fixture, credential);
    const endpoint = web.origin + "/api/v1/contexts";
    await page.goto(web.origin + "/contexts");
    await page.getByLabel("Workstation code").fill(web.code);
    await page.getByRole("button", { name:"Connect workstation" }).click();
    await expect(page.getByRole("heading", { name:"Authorization contexts" })).toBeVisible();
    await expect(page.locator("summary").filter({hasText:/browser-visible.*active/i})).toBeVisible();
    await expect(page.getByText("browser-hidden")).toHaveCount(0);
    await expect(page.getByText("No approvals or executions are visible.")).toBeVisible();
    const auth = await (await context.request.get(web.origin + "/api/v1/auth")).json();
    const headers = { Origin:web.origin, "X-Writwell-CSRF":auth.csrf };
    const originalIdentity = (await (await context.request.get(endpoint)).json()).actor;
    writeFileSync(credential,readFileSync(local(fixture.config.security.credential)));
    const unchanged = await (await context.request.get(endpoint)).json();
    expect(unchanged.actor).toEqual(originalIdentity);
    expect(unchanged.sessions.map(row=>row.id)).toEqual(["browser-visible"]);
    expect((await context.request.get(web.origin + "/api/v1/management")).status()).toBe(403);
    const invoke = async id => {
      const message = request(id,"tools/call",{name:"write_note",arguments:{path:"approval.txt",value:"synthetic browser M9"}});
      message.params._meta["io.writwell/contextCredential"] = readFileSync(local("browser-visible")).toString("hex");
      peer.send(message);
      return peer.next();
    };
    const pending = (await invoke("pending")).error;
    expect(pending.code).toBe(-32031);
    const visible = await (await context.request.get(endpoint)).json();
    const row = visible.requests.find(item => item.id === pending.data.challenge);
    expect(row).toBeTruthy();
    const change = {action:"review",id:row.id,commitment:row.commitment,approve:true};
    const data = {revision:visible.revision,change,confirmation:"APPROVE "+row.id};
    expect((await context.request.post(endpoint,{headers:{Origin:web.origin},data})).status()).toBe(403);
    expect((await context.request.post(endpoint,{headers,data:{...data,role:"owner"}})).status()).toBe(400);
    expect((await context.request.post(endpoint,{headers,data:{...data,revision:0}})).status()).toBe(409);
    expect(allCounts()).toEqual([0,0,0]);
    await page.reload();
    await page.locator("summary").filter({hasText:/write_file.*browser-visible.*pending/i}).click();
    await page.getByRole("button",{name:"Approve",exact:true}).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog.getByRole("button",{name:"Confirm decision"})).toBeDisabled();
    await dialog.getByLabel("Confirmation phrase").fill(data.confirmation);
    await dialog.getByRole("button",{name:"Confirm decision"}).click();
    await expect(dialog).not.toBeVisible();
    revision++;
    expect(allCounts()).toEqual([0,0,0]);
    expect((await invoke("resubmit")).result.structuredContent.written).toBe("approval.txt");
    expect(allCounts()).toEqual([0,1,0]);
    await fits(page, 412, 840);
    amend({action:"revoke_login",id:login});
    expect((await context.request.get(endpoint)).status()).toBe(401);
    expect((await context.request.post(endpoint,{headers,data})).status()).toBe(401);
    await page.reload();
    await expect(page.getByRole("heading",{name:"Connect as operator"})).toBeVisible();
  } finally {
    for (const close of cleanup.reverse()) await close();
  }
});

test("workstation presents an admitted HTTP route and its real lifecycle", async ({ page }) => {
  const cleanup = [];
  const { fixture } = contextFixture({ after: action => cleanup.push(action) });
  try {
    const server = await remote(fixture, "browser-http", "json");
    fixture.config.mcp_http = "127.0.0.1:0";
    const index = fixture.config.upstreams.findIndex(item => item.id === "mirror");
    fixture.config.upstreams[index] = {
      id:"mirror", transport:"streamable_http", endpoint:server.endpoint, address:"127.0.0.1",
      allow_loopback_cleartext:true,
    };
    const tool = fixture.config.bindings.find(item => item.name === "mirror_note");
    tool.flow = { kind:"transfer", destination:"public-drop", classification:"public" };
    fixture.write();
    const observed = cli(fixture, "inspect");
    expect(observed.status, observed.stderr).toBe(0);
    tool.fingerprint = JSON.parse(observed.stdout).tools.find(item => item.server === "mirror").fingerprint;
    fixture.write();
    const owner = raw(null, fixture);
    const endpoint = await waitForHttpEndpoint(owner, 45_000);
    const { digest } = enroll(fixture);
    const credential = join(fixture.root,"browser-context.credential");
    const expiration = Math.floor(Date.now()/1000)+120;
    expect(operator(fixture, ["contexts","create-session","browser-session",digest,"3",String(expiration),"0",credential]).status).toBe(0);
    const update = join(fixture.root,"active.json");
    writeFileSync(update,JSON.stringify({action:"set_session",id:"browser-session",status:"active"}));
    expect(operator(fixture, ["contexts","apply","1",update,"--confirm"]).status).toBe(0);
    const response = await fetch(endpoint, {
      method:"POST",
      headers: {
        authorization:"Bearer " + readFileSync(credential).toString("hex"),
        "content-type":"application/json", accept:"application/json, text/event-stream",
        "mcp-method":"tools/call", "mcp-name":"mirror_note", "mcp-protocol-version":"2026-07-28",
      },
      body:JSON.stringify(request(1,"tools/call",{name:"mirror_note",arguments:{path:"mirrored.txt",value:"browser fixture"}})),
      signal:AbortSignal.timeout(12_000),
    });
    expect((await response.json()).result.structuredContent.written).toBe("mirrored.txt");
    const web = await workstation(fixture);
    await page.goto(web.origin + "/overview");
    await page.getByLabel("Workstation code").fill(web.code);
    await page.getByRole("button", {name:"Connect workstation"}).click();
    await expect(page.getByText("Gateway ingress", {exact:true})).toBeVisible();
    await expect(page.getByText("stdio and http", {exact:true})).toBeVisible();
    await expect(page.getByRole("heading", {name:"Gateway observations since startup"})).toBeVisible();
    const observations = page.getByRole("table", {name:"Recent process observations"});
    await expect(observations.getByRole("row").filter({hasText:"dispatch attempted"})).toHaveCount(1);
    await expect(observations.getByRole("row").filter({hasText:"outcome recorded"})).toHaveCount(1);
    await expect(page.getByText("Active contexts", {exact:true})).toBeVisible();
    const table = page.getByRole("table",{name:"Last observed upstream state"});
    await expect(table.getByRole("row").filter({hasText:"mirror"})).toContainText("streamable http");
    await fits(page, 390, 844);
    expect(server.count()).toBe(1);
  } finally {
    for (const close of cleanup.reverse()) await close();
  }
});
test("workspace appearance, shortcuts and compact layouts use the live operator session", async ({ page, context }, info) => {
  const cleanup = [];
  const fixture = setup({ after: (fn) => cleanup.push(fn) });
  try {
    await connect(null, fixture);
    const web = await workstation(fixture);
    const remoteAssets = [];
    page.on("request", (request) => {
      if (!request.url().startsWith(web.origin + "/")) remoteAssets.push(request.url());
    });
    await page.emulateMedia({ colorScheme: "light", reducedMotion: "reduce" });
    await page.goto(web.origin + "/overview");
    const root = page.locator("html");
    await expect(root).toHaveCSS("color-scheme", "dark");
    await capture(page, info, "dark-sign-in");
    await page.getByLabel("Workstation code").fill(web.code);
    await page.getByRole("button", { name: "Connect workstation" }).click();
    await expect(page.getByRole("heading", { name: "Runtime health" })).toBeVisible();
    const trigger = page.getByRole("button", { name: "Open command palette" });
    await trigger.focus();
    await page.keyboard.press("Control+k");
    const palette = page.getByRole("dialog", { name: "Command palette" });
    const search = palette.getByRole("textbox", { name: "Search workspaces" });
    await expect(search).toBeFocused();
    await search.fill("nothing-matches");
    await expect(palette.getByRole("status")).toHaveText("No matching workspaces.");
    await search.fill("");
    await page.keyboard.press("ArrowDown");
    await expect(palette.getByRole("button", { name: "Live Sessions" })).toHaveAttribute("aria-current", "true");
    await capture(page, info, "dark-command-palette");
    await page.keyboard.press("Escape");
    await expect(trigger).toBeFocused();

    await trigger.click();
    await search.fill("settings");
    await page.keyboard.press("Enter");
    await expect(page).toHaveURL(/\/settings$/);
    await expect(page.locator("main")).toBeFocused();
    await expect(page.getByRole("radio", { name: "Dark" })).toBeChecked();
    await page.getByRole("radio", { name: "Light" }).check();
    await expect(root).toHaveCSS("color-scheme", "light");
    await page.getByRole("button", { name: "Collapse sidebar" }).click();
    await page.reload();
    await expect(page.getByRole("radio", { name: "Light" })).toBeChecked();
    await expect(page.getByRole("button", { name: "Expand sidebar" })).toBeVisible();
    await page.getByRole("button", { name: "Expand sidebar" }).click();
    await page.getByRole("radio", { name: "System" }).check();
    await expect(root).toHaveCSS("background-color", "rgb(249, 249, 247)");
    await page.emulateMedia({ colorScheme: "dark", reducedMotion: "reduce" });
    await expect(root).toHaveCSS("background-color", "rgb(23, 24, 25)");
    await expect(page.getByRole("radio", { name: "System" })).toBeChecked();

    await dashboard(page, "Contracts");
    await page.getByRole("link", { name: "Validate contract", exact: true }).click();
    await expect(page.getByText("Compile and compare a YAML draft. Validation leaves the live contract unchanged.")).toBeVisible();

    const pages = ["Overview", "Live Sessions", "Authorization contexts", "Workflow",
      "Approvals", "Contracts", "Management", "Evidence", "Replay Lab", "Verification", "Settings"];
    for (const theme of ["Dark", "Light"]) {
      await dashboard(page, "Settings");
      await page.getByRole("radio", { name: theme }).check();
      for (const label of pages) {
        const main = await dashboard(page, label);
        await expect(main.getByRole("heading", { level: 1, name: label, exact: true })).toBeVisible();
        await expect(main.getByText("Loading committed state…", { exact: true })).toHaveCount(0);
        expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
        await capture(page, info, theme.toLowerCase() + "-" + label.toLowerCase().replaceAll(" ", "-"));
      }
    }

    await dashboard(page, "Overview");
    for (const [width, height] of [[1920, 1080], [1280, 800], [1024, 768], [820, 1180], [390, 844]]) {
      await fits(page, width, height);
      await capture(page, info, "light-overview-" + width);
    }
    const menu = page.getByRole("button", { name: "Toggle navigation" });
    await menu.click();
    await expect(menu).toHaveAttribute("aria-expanded", "true");
    await page.keyboard.press("Escape");
    await expect(menu).toBeFocused();
    await menu.click();
    await dashboard(page, "Evidence");
    await expect(menu).toHaveAttribute("aria-expanded", "false");
    await fits(page, 390, 844);
    await capture(page, info, "light-evidence-390");

    await page.getByRole("button", { name: "Sign out" }).click();
    await expect(page.getByRole("heading", { name: "Connect as operator" })).toBeVisible();
    await capture(page, info, "light-sign-in-390");
    expect((await context.request.get(web.origin + "/api/v1/runtime")).status()).toBe(401);
    expect(remoteAssets).toEqual([]);
  } finally {
    for (const callback of cleanup.reverse()) await callback();
  }
});
