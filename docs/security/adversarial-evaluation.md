# Defensive security evaluation

The test matrix uses synthetic temporary workspaces, local stdio or numeric loopback and trusted test executables. The positive control executes a real write on the same gateway connection used for rejection checks. The regression report records expected and observed protocol results, independent upstream counts, file effects, seed or fixture and reproduction command.

| Principal and input | Boundary and expected result | Evidence |
| --- | --- | --- |
| MCP client supplies invalid UTF-8, malformed or duplicate JSON, excessive depth, wrong IDs or unsupported versions | Bounded rejection before dispatch | WIRE-01–08 and CTRL-01 in the production report. Existing MCP tests cover oversized frames, concurrent IDs, cancellation, cursor cycles, malformed upstream output and unavailable processes. |
| MCP client supplies an unbound alias, unauthorized resource or invalid arguments | Correct rejection, zero upstream increment and no denied file | AUTH-01–03. Existing authorization and Python SDK fixtures cover exact identity, schema, cross-server isolation, clearance and restart. |
| Operator or stale client submits duplicate or mismatched approval state | Exact digest and revision required, one-use consumption | Existing MCP review suite, secure browser regression and extracted package browser case. |
| Process terminates after reservation or possible send | Keep accounting, recover unknown and make no automatic retry | STATE-01–05, existing checkpoint process-kill cases and real packaged gateway termination after an independently observed file write. |
| Operator imports modified or incomplete evidence | Signature and explicit trusted-checkpoint failures. Missing trace metadata and limited exploration remain explicit | EVID-01, evidence format suite, seeded chains and both browser suites. Original package browser gateway is stopped before artifact analysis. |
| Unauthenticated or cross-origin browser request | Host, Origin, session and CSRF checks before authorization | Workspace Playwright and API focused tests for session expiration, duplicate or missing proofs, protected SSE and exact route authority. |

The direct M6 suite passed 18 cases plus two parent tests. Its five-restart campaign preserved two real effects. Local console tooling can save the structured report with `WRITWELL_SECURITY_REPORT` set to a path and `node --test integration/mcp/adversarial.test.mjs`. The parser corpus uses seed `0x62f024b693cc50ad`, 4,096 bounded generated examples and 512 RPC identity pairs. The seeded evidence corpus checks 64 distinct signers and checkpoint chains. Existing contract, storage, replay and verification suites retain their deterministic and adverse boundary assertions. These are bounded engineering tests using local fixtures.

## Findings and remediation

The first restart campaign expected generic duplicate rejection after the second reservation. The actual state was budget exhausted and the test now checks the precise production error as well as independent counts. A concurrent local test run exposed that a reader could parse a partially appended invocation log record. Polling now counts complete JSONL records and still parses every complete record strictly. The first candidate build also found a notice filename assumption. Packaging now gathers the published notice filenames and rejects a missing notice. The Python SDK fixture needed explicit Windows process dependencies and enough time for cold startup. It uses the same supported authority and protocol path after those corrections.

The applicable dependency issues and their fixes are recorded in the [dependency audit](dependency-audit.md). Readiness depends on final hosted and package verification. The threat model treats same-user host compromise and unauthorized out-of-band execution as outside the mediated controls.
