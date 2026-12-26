"""Exercise the bundled fixture through the production CLI and operator APIs."""

import contextlib
import http.client
import importlib.util
import json
import os
import queue
import re
import subprocess
import sys
import threading
import time
from pathlib import Path
from http.cookies import SimpleCookie

from preview_package import Blocked, require
from preview_state import bounded_tree


fixture_path = Path(__file__).with_name("demo.py")
if not fixture_path.is_file():
    fixture_path = fixture_path.with_name("candidate_demo.py")
fixture_spec = importlib.util.spec_from_file_location("writwell_bundled_demo", fixture_path)
demo = importlib.util.module_from_spec(fixture_spec)
fixture_spec.loader.exec_module(demo)

OUTPUT = 512 * 1024
FRAME = 64 * 1024
STAGE_SECONDS = 12
PAYLOAD = "synthetic-preview-canary-72be1573"
WORKSTATION = re.compile(rb"Workstation (http://127\.0\.0\.1:([0-9]+))\r?\n")
BOOTSTRAP = re.compile(rb"One-use workstation code \(expires in 120 seconds\) ([a-f0-9]{64})\r?\n")


class Budget:
    def __init__(self, seconds):
        self.deadline = time.monotonic() + seconds

    def remaining(self, cap=STAGE_SECONDS):
        duration = min(cap, self.deadline - time.monotonic())
        require(duration > 0, "deadline")
        return duration


@contextlib.contextmanager
def process(args, cwd, *, binary=None):
    allowed = {"SYSTEMROOT", "WINDIR", "TEMP", "TMP", "TMPDIR"}
    environment = {name: value for name, value in os.environ.items() if name.upper() in allowed}
    child = subprocess.Popen([binary or demo.binary(), *map(str, args)], cwd=cwd, stdin=subprocess.PIPE,
                             stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=environment)
    try:
        yield child
    finally:
        if not child.stdin.closed:
            child.stdin.close()
        try:
            child.wait(timeout=3)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait(timeout=5)
        finally:
            child.stdout.close()


def reader(pipe, take, capacity):
    messages = queue.Queue(capacity)
    def read():
        try:
            for value in iter(take, b""):
                messages.put_nowait(value)
                if len(value) > (FRAME if capacity > 1 else OUTPUT):
                    break
        except (OSError, ValueError, queue.Full):
            pass
        finally:
            try:
                messages.put_nowait(None)
            except queue.Full:
                pass
    threading.Thread(target=read, daemon=True).start()
    return messages


def receive(messages, budget, limit):
    try:
        data = messages.get(timeout=budget.remaining())
    except queue.Empty as error:
        raise Blocked("deadline") from error
    require(data is not None and len(data) <= limit, "invalid_output")
    return data


def execute(budget, cwd, *args, expected=0, confirmation=None, binary=None):
    with process(args, cwd, binary=binary) as child:
        output = reader(child.stdout, lambda: child.stdout.read(OUTPUT + 1), 1)
        if confirmation:
            child.stdin.write(confirmation)
        child.stdin.close()
        code = child.wait(timeout=budget.remaining())
        require(code == expected, "process_exit")
        try:
            value = output.get(timeout=budget.remaining())
        except queue.Empty as error:
            raise Blocked("deadline") from error
        require(value is None or len(value) <= OUTPUT, "invalid_output")
        return value or b""


class Gateway:
    def __init__(self, child, budget):
        self.child, self.budget = child, budget
        self.index = 0
        self.messages = reader(child.stdout, lambda: child.stdout.readline(FRAME + 1), 4)

    def send(self, method, **params):
        self.index += 1
        params["_meta"] = {"io.modelcontextprotocol/protocolVersion": demo.VERSION,
                           "io.modelcontextprotocol/clientCapabilities": {}}
        request = {"jsonrpc": "2.0", "id": self.index, "method": method, "params": params}
        self.child.stdin.write(json.dumps(request).encode() + b"\n")
        self.child.stdin.flush()

    def request(self, method, **params):
        self.send(method, **params)
        result = json.loads(receive(self.messages, self.budget, FRAME))
        require(isinstance(result, dict) and result.get("jsonrpc") == "2.0"
                and result.get("id") == self.index and ("result" in result) != ("error" in result),
                "mcp_protocol")
        return result

    def call(self, path, payload, name="write_note", *, interrupted=False):
        args = {"name": name, "arguments": {"path": path, "value": payload}}
        if interrupted:
            self.send("tools/call", **args)
        else:
            return self.request("tools/call", **args)


@contextlib.contextmanager
def gateway(budget, root, *, binary=None):
    with process(("gateway", "serve", "--config", root / "gateway.json"), root, binary=binary) as child:
        client = Gateway(child, budget)
        listed = client.request("tools/list")
        require({item["name"] for item in listed["result"]["tools"]} == {"write_note", "export_note"},
                "configuration")
        yield client


@contextlib.contextmanager
def workstation(budget, root, *, binary=None, assets=None):
    args = ("workstation", "serve", "--config", root / "gateway.json", "--port", "0", "--lifetime", "stdin")
    if assets is not None:
        args += ("--assets", assets)
    with process(args, root, binary=binary) as child:
        lines = reader(child.stdout, lambda: child.stdout.readline(FRAME + 1), 8)
        origin = port = code = None
        for _ in range(8):
            line = receive(lines, budget, FRAME)
            match = WORKSTATION.fullmatch(line)
            if match:
                origin, port = match[1].decode(), int(match[2])
            match = BOOTSTRAP.fullmatch(line)
            if match:
                code = match[1].decode()
            if origin and port and code:
                break
        require(origin and code and 0 < port <= 65535, "configuration")
        yield origin, port, code


def workstation_login(budget, endpoint):
    origin, port, code = endpoint

    def call(category, method, path, body=None, headers=None):
        # Keep each phase independent of the previous connection's lifetime.
        try:
            with contextlib.closing(http.client.HTTPConnection("127.0.0.1", port, timeout=budget.remaining())) as client:
                client.request(method, "/api/v1" + path, body=body, headers={"Connection": "close", **(headers or {})})
                response = client.getresponse()
                data = response.read(FRAME + 1)
                require(len(data) <= FRAME, "invalid_output")
                return response, json.loads(data) if data else {}
        except TimeoutError:
            raise
        except (OSError, http.client.HTTPException) as error:
            raise Blocked(category) from error

    response, _ = call("auth_bootstrap", "POST", "/auth/bootstrap", json.dumps({"code": code}),
                       {"Origin": origin, "Content-Type": "application/json"})
    require(response.status == 200, "unexpected_outcome")
    cookie = SimpleCookie(response.getheader("Set-Cookie"))
    header = "; ".join(f"{key}={value.value}" for key, value in cookie.items())
    require(bool(header), "unexpected_outcome")
    response, authority = call("auth_session", "GET", "/auth", headers={"Cookie": header})
    require(response.status == 200 and bool(authority["csrf"]), "unexpected_outcome")
    response, _ = call("auth_session", "GET", "/sessions", headers={"Cookie": header})
    require(response.status == 200, "unexpected_outcome")
    # Logout does not read a request body. Avoid writing a payload as the server closes.
    response, _ = call("auth_logout", "POST", "/auth/logout", headers={
        "Cookie": header, "X-Writwell-CSRF": authority["csrf"], "Origin": origin,
    })
    require(response.status == 204, "unexpected_outcome")
    response, _ = call("auth_revocation", "GET", "/auth", headers={"Cookie": header})
    require(response.status == 401, "unexpected_outcome")


def invocation_count(root):
    log = root / "invocations.jsonl"
    if not log.exists():
        return 0
    with log.open("rb") as stream:
        data = stream.read(4097)
    require(len(data) <= 4096, "workspace_limit")
    return sum(bool(json.loads(line)["path"]) for line in data.splitlines())


def pause(budget, message):
    print(message, file=sys.stderr, flush=True)
    ready = queue.Queue(1)
    threading.Thread(target=lambda: ready.put(sys.stdin.readline()), daemon=True).start()
    try:
        require(bool(ready.get(timeout=budget.remaining(120))), "interrupt")
    except queue.Empty as error:
        raise Blocked("deadline") from error


class Evaluation:
    def __init__(self, root, report, interactive=False, *, binary=None, assets=None, scenario=None):
        self.root, self.report, self.interactive = root, report, interactive
        self.binary, self.assets = binary, assets
        self.scenario = scenario or demo.APP / "examples/sensitive-transfer.json"
        self.budget = Budget(420 if interactive else 150)
        self.stage = "configuration"

    @property
    def stage(self):
        return self._stage

    @stage.setter
    def stage(self, name):
        self._stage = name
        if self.report.snapshot is not None:
            self.report.data["active_step"] = name
            self.report.write_snapshot(self.report.snapshot)

    def command(self, cwd, *args, **options):
        return execute(self.budget, cwd, *args, binary=self.binary, **options)

    def result(self, *args, **options):
        return json.loads(self.command(self.root, *args, **options))

    def operator(self, *args, **options):
        return self.result("operator", "--config", "gateway.json", *args, **options)

    def done(self, **observed):
        bounded_tree(self.root.parent, live=True)
        self.report.check(self.stage, **observed)

    def denied(self, response, code, count, path):
        require(response["error"]["code"] == code and invocation_count(self.root) == count
                and not (self.root / path).exists(), "unexpected_outcome")
        self.done(upstream=count, response_code=code)

    def authorize(self, client):
        self.stage = "allowed"
        allowed = client.call("allowed.txt", PAYLOAD)
        if isinstance(allowed.get("result"), dict):
            require(not allowed["result"].get("isError"), "upstream_result")
        require(allowed["result"]["resultType"] == "complete" and invocation_count(self.root) == 1
                and (self.root / "allowed.txt").read_text(encoding="utf-8") == PAYLOAD, "unexpected_outcome")
        self.done(upstream=1)
        self.stage = "denied"
        self.denied(client.call("denied.txt", PAYLOAD), -32030, 1, "denied.txt")
        self.stage = "clearance"
        self.denied(client.call("export.txt", PAYLOAD, "export_note"), -32030, 1, "export.txt")
        self.stage = "approval"
        pending = client.call("approval.txt", PAYLOAD)["error"]
        require(pending["code"] == -32031 and invocation_count(self.root) == 1, "unexpected_outcome")
        challenge = pending["data"]["challenge"]
        review = self.operator("approvals", "show", challenge)
        require(review["approval"] == "pending" and review["binding"]["selector"]["resource"] == "approval.txt", "unexpected_outcome")
        if self.interactive:
            pause(self.budget, "Review and approve the exact pending synthetic request in Approvals. Press Enter after approval.")
        else:
            self.operator("approvals", "approve", challenge, confirmation=f"APPROVE {challenge}\n".encode())
        require(invocation_count(self.root) == 1 and not (self.root / "approval.txt").exists(), "unexpected_outcome")
        require(client.call("approval.txt", PAYLOAD)["result"]["resultType"] == "complete"
                and invocation_count(self.root) == 2 and (self.root / "approval.txt").is_file(), "unexpected_outcome")
        require(self.operator("approvals", "show", challenge)["approval"] == "consumed", "unexpected_outcome")
        self.done(before=1, after=2)
        self.stage = "substitution"
        require("error" in client.call("approval.txt", PAYLOAD), "unexpected_outcome")
        substituted = client.call("approval.txt", "different preview note")
        require(substituted["error"]["code"] == -32031 and invocation_count(self.root) == 2, "unexpected_outcome")
        self.done(upstream=2, response_code=-32031)

    def recover(self):
        self.stage = "restart"
        with gateway(self.budget, self.root, binary=self.binary) as client:
            status = self.operator("status")
            require(status["consumed"] == 2 and invocation_count(self.root) == 2, "unexpected_outcome")
            self.done(upstream=2, budget_used=status["consumed"])
            self.stage = "recovery"
            client.call("interrupt.txt", PAYLOAD, interrupted=True)
            cutoff = time.monotonic() + self.budget.remaining(3)
            effect = self.root / "interrupt.txt"
            while not effect.is_file() or effect.stat().st_size != len(PAYLOAD):
                require(client.child.poll() is None and time.monotonic() < cutoff, "deadline")
                time.sleep(0.02)
            client.child.kill()
            client.child.wait(timeout=self.budget.remaining())
        require((self.root / "interrupt.txt").read_text(encoding="utf-8") == PAYLOAD, "unexpected_outcome")
        with gateway(self.budget, self.root, binary=self.binary) as client:
            status = self.operator("status")
            require(status["unknown"] == 1 and status["consumed"] == 3 and invocation_count(self.root) == 3,
                    "unexpected_outcome")
            self.done(upstream=3, unknown=status["unknown"], budget_used=status["consumed"])
            self.stage = "budget"
            self.denied(client.call("second.txt", PAYLOAD), -32033, 3, "second.txt")


    def export(self, action, name):
        self.command(self.root, "evidence", action, "--config", "gateway.json", "--out", name)

    def offline(self):
        before = invocation_count(self.root)
        self.stage = "evidence"
        self.export("export", "evidence.json")
        self.export("checkpoint", "checkpoint.json")
        evidence = json.loads((self.root / "evidence.json").read_bytes())
        reasons = {receipt["event"].get("reason") for receipt in evidence["receipts"]}
        require({"insufficient_clearance", "explicit_deny", "budget_exhausted"} <= reasons, "unexpected_outcome")
        trust = ("--bundle", "evidence.json", "--trusted-key", "public.json", "--checkpoint", "checkpoint.json", "--json")
        valid = self.result("evidence", "verify", *trust)
        require(valid["coverage"] == "valid_checkpoint_anchored", "unexpected_outcome")
        self.done(receipts=valid["receipt_count"], coverage=valid["coverage"],
                  explicit_deny="explicit_deny" in reasons,
                  insufficient_clearance="insufficient_clearance" in reasons,
                  budget_exhausted="budget_exhausted" in reasons)

        self.stage = "checkpoint"
        prefix = self.result("evidence", "verify", "--bundle", "prefix.json", *trust[2:], expected=4)
        require(prefix["coverage"] == "valid_prefix_incomplete_checkpoint", "unexpected_outcome")
        self.done(receipts=prefix["receipt_count"], coverage=prefix["coverage"])

        self.stage = "wrong_key"
        alternate = self.root / "separate-fixture"
        demo.provision(alternate, command=self.command, pin_fixture=self.binary is not None)
        self.command(alternate, "evidence", "key", "--config", "gateway.json", "--out", "wrong-public.json")
        other_key = alternate / "wrong-public.json"
        key_distinct = json.loads(other_key.read_bytes())["public_key"] != json.loads(
            (self.root / "public.json").read_bytes())["public_key"]
        credential_distinct = (self.root / "private/operator.credential").read_bytes() != (
            alternate / "private/operator.credential").read_bytes()
        wrong = self.result("evidence", "verify", "--bundle", "evidence.json", "--trusted-key", other_key,
                            "--json", expected=3)
        require(wrong["status"] == "invalid" and key_distinct and credential_distinct, "unexpected_outcome")
        self.done(distinct_key=key_distinct, distinct_credential=credential_distinct, result=wrong["status"])

        self.stage = "changed_evidence"
        signature = evidence["receipts"][1]["signature"]
        evidence["receipts"][1]["signature"] = ("0" if signature[0] != "0" else "1") + signature[1:]
        (self.root / "changed.json").write_text(json.dumps(evidence), encoding="utf-8")
        changed = self.result("evidence", "verify", "--bundle", "changed.json", *trust[2:], expected=3)
        require(changed["status"] == "invalid", "unexpected_outcome")
        self.done()
        self.replay(trust)
        self.verification()
        self.stage = "offline_isolation"
        after = invocation_count(self.root)
        require(after == before == 3 and invocation_count(alternate) == 0, "unexpected_outcome")
        self.done(before=before, after=after)

    def replay(self, trust):
        self.stage = "baseline"
        baseline = self.result("replay", "baseline", *trust, "--contract", "demo.yaml")
        require(baseline["status"] == "matched" and baseline["comparisons"], "unexpected_outcome")
        self.done(decisions=len(baseline["comparisons"]), result=baseline["status"])
        self.stage = "counterfactual"
        original = (self.root / "demo.yaml").read_text(encoding="utf-8")
        alternative = original.replace("denials:\n", "denials:\n  - {server: fixture, tool: write_file, "
                                       "action: write, resource: allowed.txt}\n")
        (self.root / "alternative.yaml").write_text(alternative, encoding="utf-8")
        comparison = self.result("replay", "compare", *trust, "--mode", "sequential", "--contract", "alternative.yaml")
        history = comparison["comparisons"]
        facts = [(row["sequence"], row["recorded_execution"]) for row in history]
        preserved = facts == [(row["sequence"], row["recorded_execution"]) for row in baseline["comparisons"]]
        hypothetical = any(row["context"] == "hypothetical_continuation" for row in history)
        divergence = comparison["first_divergence"]
        require(preserved and hypothetical and divergence == history[0]["sequence"]
                and history[0]["recorded_execution"] == "success", "unexpected_outcome")
        self.done(divergence=divergence, preserved_facts=preserved, hypothetical=hypothetical)

    def verification(self):
        original = self.scenario
        safe = json.loads(original.read_bytes())
        safe["contract"] = safe["contract"].replace("public-drop: confidential", "public-drop: public")
        (self.root / "restrictive.json").write_text(json.dumps(safe), encoding="utf-8")
        self.stage = "restrictive"
        checked = self.result("verify", "check", "--scenario", "restrictive.json", "--json")
        require(checked["status"] in {"no_counterexample_within_bounds", "exhaustive_for_declared_finite_model"},
                "unexpected_outcome")
        self.done(states=checked["explored_states"], transitions=checked["explored_transitions"], result=checked["status"])
        self.stage = "counterexample"
        found = self.result("verify", "check", "--scenario", original, "--out", "counterexample.json",
                            "--json", expected=5)
        reproduced = self.result("verify", "reproduce", "--counterexample", "counterexample.json", "--json")
        steps = len(found["counterexample"]["trace"]["steps"])
        require(found["status"] == "counterexample_found" and steps > 0
                and reproduced == found["counterexample"], "unexpected_outcome")
        self.done(states=found["explored_states"], transitions=found["explored_transitions"],
                  depth=found["max_reached_depth"], step_count=steps, reproduced=True, result=found["status"])
        self.stage = "inconclusive"
        limited = self.result("verify", "check", "--scenario", "restrictive.json", "--max-states", 1,
                              "--json", expected=4)
        require(limited["status"] == "inconclusive_resource_limit", "unexpected_outcome")
        self.done(states=limited["explored_states"], transitions=limited["explored_transitions"], result=limited["status"])

    def run(self):
        demo.provision(self.root, preview=True, command=self.command, pin_fixture=self.binary is not None)
        self.done()
        self.stage = "gateway_discovery"
        with gateway(self.budget, self.root, binary=self.binary) as attached, workstation(self.budget, self.root, binary=self.binary, assets=self.assets) as endpoint:
            self.done()
            self.stage = "workstation_auth"
            if self.interactive:
                origin, _, code = endpoint
                print(f"Local browser only: {origin}\nOne-use code: {code}", file=sys.stderr)
                pause(self.budget, "Sign in and inspect Overview and Live Sessions. Press Enter to run the first synthetic calls.")
            else:
                workstation_login(self.budget, endpoint)
                self.done()
            self.authorize(attached)
            if self.interactive:
                pause(self.budget, "Inspect denial and approval receipts. Press Enter to exercise synthetic restart and recovery.")
        self.stage = "evidence"
        self.export("key", "public.json")
        self.report.signing_key(json.loads((self.root / "public.json").read_bytes())["public_key"])
        self.export("export", "prefix.json")
        self.recover()
        if self.interactive:
            self.stage = "workstation_auth"
            with gateway(self.budget, self.root, binary=self.binary), workstation(self.budget, self.root, binary=self.binary, assets=self.assets) as endpoint:
                origin, _, code = endpoint
                print(f"Local browser only: {origin}\nOne-use code: {code}", file=sys.stderr)
                pause(self.budget, "Sign in and inspect the recovered unknown execution. Press Enter to verify offline.")
                self.done()
        self.offline()
        if self.interactive:
            with gateway(self.budget, self.root, binary=self.binary), workstation(self.budget, self.root, binary=self.binary, assets=self.assets) as endpoint:
                origin, _, code = endpoint
                print(f"Local browser only: {origin}\nOne-use code: {code}", file=sys.stderr, flush=True)
                print(f"Local analysis files: {self.root}", file=sys.stderr, flush=True)
                pause(self.budget, "Use Evidence, Replay and Verification with the named local files in preview-guide.md. Log out, then press Enter to finish.")
