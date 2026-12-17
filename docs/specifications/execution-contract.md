# Agent Execution Contract

M1 implements the `writwell.aec/v1alpha1` subset below. Callers supply normalized request metadata and time according to the [threat model](../security/threat-model.md).

## Contract shape

| Field | Meaning |
| --- | --- |
| `api_version` | Required schema string. M1 accepts exactly `writwell.aec/v1alpha1`. |
| `id`, `revision` | Required operator identifier and positive 32-bit unsigned integer. |
| `objective` | Required reviewer-facing string of at most 1,024 UTF-8 bytes with non-whitespace text. Evaluation ignores the text. |
| `permissions`, `denials`, `approvals` | Required lists of exact selectors. An empty list is valid. Each selector contains `server`, `tool`, `action` and `resource`. Every approval must have a matching permission. |
| `session.max_dispatches` | Required integer from 1 through 100,000. Every successful reservation consumes one slot. |
| `session.max_duration_seconds` | Optional integer from 1 through 604,800. Defaults to 3,600. |
| `information_flow.destinations` | Optional mapping from destination identifier to maximum classification. Defaults to empty. |
| `information_flow.deny` | Optional list of `from` classification and `to` destination pairs. Each destination must be declared. Defaults to empty. |

Identifiers are case-sensitive ASCII labels with an alphanumeric first character. The remaining characters are letters, digits, underscore, dash or period. The limit is 64 bytes. The tool identifies a bound callable within its server, and the action identifies its operator-defined operation. Both must match independently.

Resource labels are case-sensitive strings of at most 256 bytes using the same alphabet and slash as a separator. Empty, `.` and `..` segments are forbidden. The evaluator compares the label verbatim. The M2 gateway binds the label to the same validated argument value that it dispatches. The upstream retains authority over path resolution and actual containment. See [gateway configuration](gateway-configuration.md).

## Parsing and semantic validation

One UTF-8 YAML document may contain at most 65,536 bytes, 16 levels and 8,192 nodes, including keys. The root is a mapping. The grammar accepts block and inline mappings and sequences, plain and quoted scalar strings, plain unsigned decimal integers and optional document start and end markers. Quote scalar strings that resemble numbers, booleans or null. Integer fields reject quotes, signs, leading zeroes, decimal fractions, exponents and non-decimal bases.

The compiler rejects duplicate decoded keys, duplicate rules within a list, unknown fields, unsupported versions or constraints, malformed types and unbound approval or flow rules. Merge keys, complex keys, directives, explicit tags, anchors, aliases, literal or folded block scalars, byte order marks, invalid UTF-8 and multiple documents are unsupported. Unimplemented constraints such as `invariants` fail validation.

Runnable synthetic contracts include [local read](../../contracts/examples/local-read.yaml) and [approved update](../../contracts/examples/approved-update.yaml).

## Deterministic evaluation

Evaluation consumes a compiled contract, a typed request, a session snapshot and an explicit time in whole Unix seconds.

1. An exact denial yields `explicit_deny`. A missing exact permission yields `default_deny`.
2. The session must bind the contract digest, be active and have a state timestamp at or before evaluation time.
3. For transfers, the destination must exist. Applicable flow denials take precedence. The effective classification must fit the destination clearance.
4. The session must have budget left.
5. An approval rule yields `approval_required` and a bound challenge. An eligible request without an approval rule yields `allow`.

A challenge binds the contract digest, session ID, complete normalized M1 request including its identity and flow metadata, exact approval rule, session revision and expiration. Expiration is the earlier of session expiry and 300 seconds after evaluation. The pure decision describes the challenge. The M3 gateway separately persists the original request identity, exact argument digest and schema pin. See [approval authority](approval-authority.md) for authenticated approval and transactional consumption.

## Session state

A caller creates sessions in a capacity-bounded, thread-safe store. IDs are unique within that store and remain registered after expiration or termination. Creation binds an immutable compiled contract, starts at revision zero and sets expiry to creation time plus the contract duration. A session is active from creation up to, but excluding, expiry.

The live reservation API takes the current revision, locks the session, checks identifiers and revision, evaluates policy and atomically records a reservation only on allow. A successful reservation advances the revision, records the request and time, spends one budget slot and raises confidentiality as needed. It records intent to use capacity. Upstream execution and outcomes belong to the runtime.

Reusing a reserved ID with the same normalized request returns a duplicate error. A different selector or different flow metadata under that ID returns a conflict. Both checks precede the revision check. Denials and pending approvals create no request ledger entry and consume no budget. A stale revision cannot mutate state. Explicit termination and the first expiry observed by a current-revision mutation attempt advance the revision, and both are terminal. Snapshot reads and pure evaluations never mutate a live session. Count, revision and expiry calculations use checked arithmetic.

The gateway uses the same evaluator with a versioned SQLite session snapshot, a persisted time high-water mark and exclusive ownership. The in-memory session store remains available for offline callers and tests. See [durable authorization](durable-authorization.md).

## Confidentiality

The classifications in increasing order are `public`, `internal`, `confidential` and `restricted`. A session starts at `public`. The effective class is the maximum of the session class and the request metadata class. Successful reservations advance the session class to that maximum, including when the upstream outcome is uncertain or never observed.

A trusted binding marks each request as local to the session trust boundary or as a transfer to a named destination. A transfer requires a declared destination with sufficient clearance. A denial with `from` class C blocks any effective class at or above C to its exact `to` destination. Understating the current request's class cannot lower the class carried by the session. The caller must accurately classify the highest expected exposure for the operation and reject unclassified or unmodeled external transfers.

The metadata expresses binding-level facts. The engine makes no semantic inference about content, indirect channels, external side effects or host-level data flow.

## Canonical identity

The digest is lowercase hexadecimal SHA-256 over the ASCII bytes of `writwell.compiled-aec.v1`, one zero byte and the compact UTF-8 JSON representation of the compiled policy. The representation uses standard JSON escaping as emitted by the locked `serde_json` dependency, without a BOM or trailing newline.

- Contract keys are emitted in the order `api_version`, `id`, `revision`, `objective`, `permissions`, `denials`, `approvals`, `session`, `information_flow`.
- Selectors sort by server, tool, action and resource in case-sensitive ASCII order. Their object keys follow the same order.
- Session keys are `max_dispatches`, then `max_duration_seconds`. Information flow keys are `destinations`, then `deny`. Destinations sort by ASCII identifier. Flow denials sort by classification rank, then destination, with `from` before `to` in the serialized object.
- Comments, source mapping key order, rule list order, scalar quoting that preserves decoded value and omission of explicit defaults have no effect on identity. The full compiled policy includes contract labels and objective. Canonicalization preserves all compiled rules, including semantically redundant rules across categories.

The golden digest of [local read](../../contracts/examples/local-read.yaml) is `0d87fc33bb6af36aa3427d596269457eeb82abe40e965e24713433bcc8112a76`.

## CLI

`validate`, `inspect` and `digest` load the same compiled representation. `evaluate` uses a fresh initial snapshot and requires IDs, an exact selector, classification and evaluation time. Creation time defaults to evaluation time. `--destination` declares a modeled transfer. Evaluation never dispatches upstream or reserves budget.

Use `--json` to emit a JSON result on stdout and a structured error on stderr. Policy denials and approval challenges are decisions on stdout. `inspect --json` shows the compiled policy as data. Use `digest` for the canonical identity.

| Exit code | Meaning |
| --- | --- |
| 0 | Successful command or allow decision |
| 1 | File or I/O error |
| 2 | Invalid invocation or normalized request input |
| 3 | Invalid contract |
| 4 | Deny decision |
| 5 | Approval required |

## Registering a policy revision

Managed registration uses this same compiler. Validate the contract against the proposed snapshot before activation. Name each server, tool and action exactly, including selectors that deny access. A transfer pin must name a destination declared by the policy. See [managed configuration](managed-configuration.md).
