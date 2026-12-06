# Threat model

Status **planned controls**. M0 contains developer scaffolding and makes no enforcement claim.

## Assets, actors and trust

Assets include operator authority, normalized requests, session identity and budgets, approval state, upstream credentials, confidential tool inputs and outputs, and evidence integrity. Actors include the operator, an agent client controlled by external content, configured upstream processes, local users and investigators. Trusted components are the runtime code and its deployment, operator configuration, protected credential and signing key storage, and the verifier's independently supplied trust anchors. Treat requests, tool catalog data and tool responses as untrusted, even from a configured upstream.

Trust boundaries are client to mediator, mediator to upstream, users to the local control plane, and evidence producer to verifier. See the [architecture](../architecture/overview.md) for the planned transaction boundary.

| Scenario or surface | Planned control | Residual risk |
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
