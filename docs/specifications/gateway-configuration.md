# Gateway configuration

Supply an operator-controlled JSON file to `writwell gateway validate|inspect|serve --config <path>`. The file is limited to 65,536 bytes. Unknown fields, duplicate decoded keys, duplicate server identities or exposed tool names, and malformed values fail validation.

| Field | Semantics |
| --- | --- |
| `version` | Required. `writwell.gateway/v1alpha1`. |
| `contract` | Required path to the M1 YAML contract. Relative paths resolve from the configuration directory. |
| `session_id` | Required validated Writwell session ID. The contract sets duration and budget. Creation binds the compiled contract digest. |
| `workflow` | Optional trusted workflow ID. Provision a new database for [workflow mode](workflow-lifecycle.md). MCP clients do not supply this value. |
| `upstreams` | One to eight configured upstreams. Each has an `id`, `executable`, `args`, `working_directory` and `inherit_environment`. |
| `bindings` | One to 64 bindings, each with `name`, `server`, `tool`, `action`, `resource_argument`, `flow` and `fingerprint`. |
| `limits` | Required bounded runtime settings below. |
| `security` | Required for serving. Versioned durable state, operator and recovery settings below. |
| `logging` | `off` or `outcomes`. Outcomes produces bounded, best-effort JSON diagnostics on stderr without arguments, results or child stderr. |

An upstream executable and working directory must be absolute and resolve to an existing file and directory. Windows requires a resolved `.exe` file. The gateway invokes the configured executable directly with an explicit vector of up to 32 arguments, each at most 2,048 bytes. Child environment inheritance is cleared and only explicitly named variables are copied. The list permits up to 32 ASCII name entries. Launching a configured process trusts that executable's code, behavior, and operating-system authority.

A binding's `name` is the exact gateway-visible tool name. `server` references an upstream identity. `tool` is the exact upstream callable and `action` is the exact contract action. `resource_argument` names a required top-level string property in the pinned input schema. The gateway validates the complete argument value, rejects undeclared top-level fields and derives the exact resource label from the same argument value it forwards. The operator must verify that this field identifies the tool's actual resource for every allowed argument combination.

`flow` is either `{"kind":"local","classification":"confidential"}` or `{"kind":"transfer","classification":"public","destination":"review"}`. The operator defines the classification and destination. A transfer is eligible only when the same contract declares the destination and its clearance, and the M1 evaluator permits the effective session class. A local binding represents activity within the configured session's trust boundary.

| Limit | Accepted values and behavior |
| --- | --- |
| `request_bytes` | 512–262,144. Downstream input and upstream request frame limit. |
| `response_bytes` | 1,024–1,048,576. Upstream response and downstream output frame limit. |
| `max_tools` | 1–256 discovered tools per upstream. |
| `max_pages` | 1–32 pages per upstream. Cursor bytes are capped at 256. |
| `max_schema_bytes` | 64–16,384 encoded bytes per input or output schema. Binding validation also limits schema nesting to eight levels. |
| `startup_ms` | 100–60,000 milliseconds for serve startup, and per-upstream for inspect. |
| `request_ms` | 50–60,000 milliseconds for an upstream exchange or downstream response write. |
| `shutdown_ms` | 50–5,000 milliseconds per child, including a short EOF grace period and forced termination if needed. |
| `max_in_flight` | Must be 1. The gateway is serial across upstreams. |

M10 adds the optional loopback `mcp_http` listener and trusted `streamable_http` upstream entries in managed multi-context mode. [Streamable HTTP deployment and security](streamable-http.md) describes configuration, credential handling and the new transport bounds.

## Durable security

A live configuration includes a `security` object. Offline validation and upstream fingerprint inspection can also read earlier configuration files. Live serving requires the following fields.

| Field | Semantics |
| --- | --- |
| `version` | `writwell.security/v1alpha1`. |
| `database` | Explicit `.sqlite` path. Relative paths resolve from the gateway configuration directory. |
| `credential` | Explicit `.credential` path in the same managed private state directory. |
| `endpoint` | IPv4 loopback address `127.0.0.1:<port>`. Port 0 binds an available port and writes the operator address to the state directory. |
| `approval_seconds` | Challenge lifetime of 1–300 seconds, capped by session expiry. |
| `max_records` | 32–50,000 request records per database. Reaching the limit prevents new authorization records. |
| `resume` | `require_existing`. Serving never creates or replaces the database. |
| `durability` | `wal_full`. |
| `recovery` | `mark_unknown`. |

Initialize the database with `writwell storage init --config <path>`, which creates a new dedicated private directory. Initialize the operator with `writwell operator --config <path> init` before launching the gateway. The configured contract lifetime begins at storage initialization. Use distinct directories for separate SQLite owners. Opt-in multi-context sessions share one owner's directory. See [durable authorization](durable-authorization.md) and [approval authority](approval-authority.md).

## Enrollment and fingerprinting

`validate` checks configuration, local paths and the contract with no subprocess launch. `inspect` launches configured executables and performs discovery and listing only. It emits the discovered schemas and candidate fingerprints for explicit operator review. An all-zero digest can be used as a syntactically valid placeholder while preparing a draft for inspection. Standalone `serve` requires matching tool schemas and fails startup on a mismatch. Managed mode makes the affected upstream unavailable and can continue serving unaffected routes. Validation preserves the declared pins.

The database may be initialized or upgraded offline using the [storage and evidence commands](cli.md#durable-state-and-evidence). M4 replay capture is selected at that boundary.

The fingerprint is SHA-256 over ASCII `writwell.mcp-tool-schema.v1`, one zero byte, and compact UTF-8 JSON of the configured server ID, exact upstream name, input schema and output schema. The keys are `server`, `name`, `inputSchema` and `outputSchema`. Object keys sort recursively. Array order is preserved, and the absent output schema is represented as null. Descriptions and annotations outside the schemas are discarded. The fingerprint identifies the definition, and the operator retains responsibility for executable integrity.

The accepted JSON Schema 2020-12 subset includes primitive types, objects with `properties` and `required`, `additionalProperties: false`, homogeneous array `items`, `enum`, `const`, length, item-count and numeric bounds, and `title`, `description` and `default` annotations. The dialect marker may appear only at the root and must identify 2020-12. Reference keywords, remote retrieval, pattern matching, and applicators outside this list fail binding validation. Input closure rejects any undeclared top-level key even if the registered schema leaves it open. Arguments are neither defaulted nor coerced.

The [integration configuration fixture](../../integration/mcp/fixtures/gateway.json) contains the reviewed SDK server fingerprint. The [demonstration](../../integration/mcp/demo.test.mjs) substitutes the local Node executable and a fresh temporary directory, loads the [synthetic contract](../../integration/mcp/fixtures/contract.yaml), and validates the resulting configuration before a process is launched.

## Opt-in multi-context mode

Set context_budget on a new managed, durable owner and omit the legacy
workflow field. The owner budget is positive and at most 100,000.
Each upstream declares integrity as a native executable SHA-256 or a
script pin with the interpreter SHA-256, zero-based entrypoint argument
index, entrypoint SHA-256 and up to eight additional declared inputs.
Pins refer to absolute local paths. They are checked at admission and
before launch. Configuration profile inspection commits declared metadata.
A mismatching managed upstream becomes unavailable without lending its
bindings to another process. See [M9 runtime trust](multi-context-authority.md#persistence-and-trust).
