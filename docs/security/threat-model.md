# Threat model

The local stdio gateway commits durable policy authority and signed evidence before forwarding supported tool calls. The scenario table includes current controls and later design work.

The [defensive evaluation matrix](adversarial-evaluation.md) ties adversarial inputs to the live boundary, independent counters or verification output and the supported scope. The [security claims matrix](claims.md) records the enforcement mechanism and assumptions.

## Runtime trust boundary

The downstream client is untrusted. The operator controls the gateway configuration, executable paths, parameters, working directories, environment inheritance, contract and binding pins. The gateway validates the wire request, derives exact policy labels from the pinned binding and forwards the same validated arguments only after atomic reservation. Upstream catalog and result messages are untrusted. The configured executable remains trusted to honor its reviewed semantics.

Classification, destination and the local versus transfer distinction are trusted binding metadata. Local operations must keep data within the session trust boundary. The evaluator combines that metadata with monotonic session state, rejects unknown or insufficiently cleared destinations and applies policy flow denials. Unmodeled operations and incorrect classification can bypass the model. Semantic classification, host-level data-loss prevention and general information-flow tracking are outside its scope.

A live reservation atomically spends one slot in an exclusively owned SQLite session. Pending approvals carry no dispatch authority. The gateway can consume an authenticated, unexpired grant for the exact request only in the reservation transaction. Expiry, termination, consumption and accounting survive restart. Recovery records unfinished operations as unknown without replay. An earlier snapshot supports offline decisions at its stated revision. The offline contract commands evaluate only. The stdio gateway is the runtime dispatch boundary.

The separate loopback operator protocol authenticates every command and response. Protected state files and the HMAC verifier share the operator trust boundary. Same-user compromise, malicious database modification, stale backup rollback and live changes behind a pinned schema remain deployment risks.

Schema identity covers the startup catalog for an established process. Pins cannot prove executable integrity or detect silent implementation drift. Dispatch failure, cancellation and timeout may follow a side effect, so reservations and confidentiality increases remain charged. Direct-child supervision does not constrain descendants or undo effects. Resource labels are lexical. Symlinks, junctions, aliases, case folding, races and actual path containment remain upstream and deployment responsibilities.

The workstation adds a browser-to-loopback boundary. It binds IPv4 loopback, validates the exact host and origin, requires a short-lived one-use terminal bootstrap code, and checks both an HttpOnly operator session and a separate CSRF token for mutations. The gateway still rechecks the exact approval commitment and session revision. Browser artifacts are bounded, untrusted and possibly sensitive even when signed. Local processes and hostile extensions remain part of the host trust assumptions. See [workstation security](workstation.md).

M10 confines HTTP ingress to authenticated IPv4 loopback and declares trusted egress address, endpoint, TLS trust and credential reference under the same owner. Network loss after an attempt is an uncertainty boundary. Review [transport and deployment assumptions](../specifications/streamable-http.md).

## Assets, actors and trust

Assets include operator authority, normalized requests, session identity and budgets, approval state, upstream credentials, confidential tool inputs and outputs, and evidence integrity. Actors include the operator, an agent client controlled by external content, configured upstream processes, local users and investigators. Trusted components are the runtime code and its deployment, operator configuration, protected credential and signing key storage, and the verifier's independently supplied trust anchors. Treat requests, tool catalog data and tool responses as untrusted, even from a configured upstream.

Trust boundaries are client to mediator, mediator to upstream, users to the local control plane, and evidence producer to verifier. See the [architecture](../architecture/overview.md) for the live reservation boundary.

| Scenario or surface | Control | Residual risk |
| --- | --- | --- |
| Indirect prompt injection or malicious tool output | Independently evaluate every mediated dispatch and constrain output presentation. | Allowed operations can still be harmful within granted authority. |
| Unauthorized resource access | Pin tool bindings and schemas, normalize typed resources and deny unknown inputs. | Upstream resource resolution and side effects can differ from the model. |
| Confidential transfer | Restrict registered, explicitly modeled source and destination edges and minimize logs. | Semantic content, indirect channels and direct tools remain outside coverage. |
| Tool schema drift | Revalidate catalog changes, disable stale bindings and require reviewed activation. | An unchanged schema can disguise changed upstream behavior. |
| Approval replay or request substitution | Bind approval to session, contract, tool, exact request, schema, nonce and expiry. Consume transactionally. | Compromised operator credentials or upstream deployment can invalidate assumptions. |
| Concurrent budget consumption or session identity confusion | Server-owned session mapping, transactionally reserved limits and unique approval IDs. | Shared privileged processes can undermine isolation. |
| Malformed JSON-RPC or process abuse | Bound framing and decoding, validate types and reject unsupported methods. Cap pending requests and timeouts. | A configured process can still deny service. |
| Upstream failure or cancellation | Correlate each result and preserve unknown outcomes after possible dispatch. | A timed-out action can have happened. |
| Persistence failure | Stop dispatch before durable intent on write failure. Reconcile unresolved intents after restart. | Disk or process failure after send can delay evidence finalization. |
| Evidence change, truncation or rollback | Use chained canonical records, protected signatures and independently retained checkpoints. | A verifier without a fresh trust anchor cannot establish completeness. |
| Control-plane exposure | Bind locally, authenticate privileged operations and constrain origin and credential use. | Loopback alone offers weak protection from other local processes. |
| Direct tools or host access | Deployment restricts available paths and ambient upstream credentials. | Writwell cannot govern actions that bypass mediation. |

Comprehensive host sandboxing, perfect data provenance, semantic injection detection and universal MCP compatibility are outside scope.

## Evidence and analysis boundaries

| Surface | Implemented control | Residual risk |
| --- | --- | --- |
| Receipt modification, substitution and format downgrade | Bounded strict decoding, version/domain checks, trusted Ed25519 key, signed context and linked sequence. | A malicious signer can issue false assertions. A compromised private key can produce equally valid signatures. |
| Database rollback and suffix deletion | Startup validates signatures and checks covered operational fields. A separate, trusted checkpoint establishes coverage through its retained sequence. | Coordinated rollback to a valid earlier state is detectable only with a later external anchor. A locally colocated checkpoint provides no independence. |
| Sensitive normalized data | Default evidence excludes resource labels, full arguments and results. Replay metadata requires explicit capture. | Identifiers and low-entropy commitments can reveal operational details. Private directories depend on OS identity and trustworthy host access. |
| Analysis inputs and conclusions | Strict finite scenarios, explicit model bounds and verified metadata, with missing data and resource exhaustion reported separately. | Alternative responses and future decisions are unknown. The model covers its declared finite abstraction. |

See [signed evidence](../specifications/evidence.md), [trace replay](../specifications/replay.md) and [bounded verification](../specifications/verification.md).

[M7 workflow boundaries](../specifications/workflow-security-model.md) share monotonic state across tools in one configured session. Transfers outside this mediated workflow, malicious upstream behavior and host data movement require separate controls.

## Managed configuration

Stable IDs, exact schema pins and immutable snapshot bindings reduce substitution risk. The operator owns the admitted launch inputs, policy and SQLite directory. Writwell commits launch configuration and selected environment values and does not elevate its commitment into an executable byte identity or host isolation claim. Cross-database administration, local administrator compromise, already-started effects and trust in upstream data classifications remain outside this boundary. See [managed configuration](../specifications/managed-configuration.md).

## Multi-context trust assumptions

One gateway owns each SQLite database. Scoped authorization uses a capability
delivered locally to the intended session, and operator credentials are
independent. Shared accounting and conservative confidentiality apply to
mediated reservations under that owner. Delegated actors have bounded scopes
and lose authority when their role revision or login is revoked. Executable
and declared script content is checked at the supported launch boundary.
The host must protect path components and code between validation and launch.
Ungoverned tools, shared external resources and previously committed attempts
retain the existing host trust boundary. See the
[context authority specification](../specifications/multi-context-authority.md).

### Maintenance and local diagnostics

The trusted operator selects admitted HTTPS credential or explicit CA changes using the exclusive local owner. Affected contexts must close first. Startup requires the signed selection and matching launch configuration, and the fresh transport generation does not carry prior permits. Rollback appends an administrative event and cannot restore a previous database, revoke a revocation or replay an external effect. Rotation does not validate host administration or the identity of a remote executable. [Operational maintenance](../specifications/operational-maintenance.md)

Process observations indicate readiness, last observed upstream status and bounded failure categories to the owner. Durability and evidence come from the authoritative ledger. A process-local observation cannot establish the disposition of a remote operation whose response was lost. Synthetic support exports are explicitly projected from allowed fields. Keep raw operational state, signing keys, configuration and full logs within the trusted boundary.
