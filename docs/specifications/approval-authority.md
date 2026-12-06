# Approval authority

A policy-required call first produces an MCP error `-32031` with an opaque challenge reference and expiration. No upstream invocation occurs. An authenticated local operator retrieves that challenge separately. After approval, the client resubmits the exact `tools/call` as an ordinary request. The client sends no approval ID, grant, or continuation token. This exact-resubmission convention belongs to Writwell and uses the ordinary MCP request envelope.

## Exact binding and lifecycle

The stored challenge associates an original gateway-generated request identity with the session, contract and effective security configuration. Its digest covers the exact exposed name, server, tool, action, resource, trusted flow requirements, pinned schema fingerprint and complete validated argument value. The digest uses SHA-256 over ASCII `writwell.durable-request.v1`, a zero byte and compact UTF-8 JSON with sorted object keys. Arrays preserve order. The request identity and transport IDs are separate. The original challenge ID remains the execution ledger identity after an approved resubmission.

The durable store evaluates the policy again at resubmission. It checks current expiry, revocation, session state, confidentiality, budget and schema binding. The matching grant is consumed atomically with the reservation and execution intent. A changed payload has a different digest and needs its own grant if eligible. A consumed approval stays consumed after failing dispatch or restarting. Pending and unconsumed approved records can survive a restart with the same session and effective configuration after fresh upstream schema verification. A permit is held only inside its original running gateway and must match the currently established upstream generation.

| From | Actor and condition | To |
| --- | --- | --- |
| No entry | Gateway evaluates an approval-required exact request | Pending |
| Pending | Authenticated operator approves the displayed challenge and exact digest before expiry | Approved |
| Pending | Authenticated operator denies | Denied |
| Approved | Authenticated operator revokes before consumption | Revoked |
| Pending or approved | Persisted deadline or session inactivity is observed | Expired |
| Approved | Exact re-evaluated request and committed reservation | Consumed |

Denied, revoked, expired and consumed rows are terminal. Expiration is the earlier of the configured challenge lifetime and session expiry. Issuance and state changes retain actor and time. A matched approval is valid only for the original exact rule and operation.

## Operator authentication and review

The gateway binds its separate operator service only to IPv4 loopback at `127.0.0.1`. Its framed JSON protocol is separate from HTTP and MCP, so browser-origin requests carry no authority. The listener limits connection count, frame size and handshake duration. Port zero lets the operating system choose a port, and the gateway publishes the address in its protected state directory. Wait for gateway readiness before connecting after a restart.

`writwell operator --config <path> init` generates a 32-byte OS-random credential in the private state directory and stores a domain-separated SHA-256 verifier for the operator role in SQLite. The verifier is password-equivalent and protected with the database. Per-connection nonces and HMAC-SHA-256 authenticate both peers, bind the command and response, and prevent replay of a captured command. The credential itself stays off the wire and is absent from arguments, ordinary logs and Git. The protocol authenticates messages but does not encrypt local traffic. Programs able to read the protected state or assume the operator's OS privileges remain outside the guarantee.

Run `operator rotate` while the gateway is stopped. Rotation authenticates the current credential, stages a private replacement, commits the new verifier, and installs the replacement. If interrupted between commit and file installation, rerun rotation offline to finish with the staged credential. Old credentials fail after rotation. If initial credential enrollment was interrupted before its database commit, preserve the evidence and clear the orphan credential in the protected directory before retrying enrollment.

`operator approvals show <id>` shows the exact resource, server, tool, action, classification, schema pin, contract, session, rule, digest, timestamps and redacted argument names. Approval authorizes a real operation. The CLI displays the record and requires typing `APPROVE <id>`. The signed mutation contains the exact displayed digest and the server checks that state and digest again. A noninteractive terminal may send the same confirmation line on stdin with valid credentials. Tool arguments and MCP metadata cannot perform any operator command.
