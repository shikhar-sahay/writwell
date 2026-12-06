# Agent Execution Contract

Status **provisional**. The YAML examples describe revision `writwell.aec/v1alpha1` for M1 design. M0 has no parser or evaluator.

## Contract shape

| Field | Meaning |
| --- | --- |
| `api_version` | Schema discriminator. Unsupported versions fail compilation. |
| `id`, `revision` | Operator-controlled ASCII identifier and positive integer revision. Activation pins a compiler-defined digest as well as these labels. |
| `objective` | Human-readable task description for review. Evaluation has no natural-language input. |
| `permissions`, `denials`, `approvals` | Lists of exact selectors with `server`, `action`, and `resource`. Each list may be empty. |
| `session.max_dispatches` | Positive integer maximum of durable dispatch reservations. |
| `information_flow.deny` | Optional list of exact dispatch-edge pairs with `from` and `to` operator-registered labels. |
| `invariants` | Optional list of supported finite-state assertions. |

A tool binding maps an MCP action and a pinned input schema to a typed resource value. Selectors match a configured server ID, exact tool name and exact normalized value of that binding. Initially a filesystem binding may allow existing regular files beneath one registered fixture root. Path resolution, containment and symlink handling must be part of that binding and tested before claims are made. Unknown bindings, paths with ambiguous normalization and unsupported tool schemas fail closed. The initial grammar has no glob, environment interpolation or implicit wildcard.

## Decision order

1. Reject invalid contracts and unnormalizable requests before evaluation.
2. Apply explicit denials and forbidden information-flow edges. A required edge that cannot be classified also denies.
3. Require a matching permission. Missing permission denies by default.
4. Enforce current session limits. Missing required state or exhausted budget denies.
5. Require a matching approval where the selector appears in `approvals`. Approval carries a normalized request digest, session, contract digest, tool binding and schema fingerprint, expiry and unique nonce. Consumption is atomic with the reservation.
6. Produce a dispatch-eligible decision. The runtime may forward only after persisting intent and the exact request binding.

When flow rules are configured, a binding must supply source and destination labels on each in-scope request. Initial labels are operator-provided provenance for explicitly modeled edges, such as a registered fixture read into an agent session. Semantic inference, taint propagation through an LLM, and claims about out-of-band transfers are outside this model.

## Validation and invariants

Reject unknown keys, invalid UTF-8, duplicate keys, ambiguous scalars, unsupported YAML constructs, invalid integer ranges, unsupported selectors and unknown invariant kinds. A compiler must diagnose rule references and support deterministic digests. The initial model includes `dispatches_within_budget` and `never_dispatch` with a selector. The first bounds the count of durable reservations. The second asserts that no reachable dispatch transition matches the selector. Invariants are verification inputs. Live controls come from the policy and runtime rules above.

Examples include [local read](../../contracts/examples/local-read.yaml) and [approved update](../../contracts/examples/approved-update.yaml).
