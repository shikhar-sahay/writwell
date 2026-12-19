# Offline authorization replay

M10 context replay adds the signed ingress, upstream admission record and generation to evaluation results. [Transport evidence and replay](streamable-http.md#offline-analysis-and-workstation) describes the format and offline boundary.

A version-1 evidence bundle doubles as a replay trace when its signed activation selects `authorization_metadata`. Select this at initialization or migration with `--capture-replay`. The capture choice is fixed for the chain. The trace includes derived exact selectors, trusted classifications and named destinations, evaluator version, explicit time, session state, policy verdicts and reasons, operational dispositions, approvals and execution states. It excludes complete arguments and tool results. Digests cannot recover omitted data.

Each analyzed request is part of the event bytes authenticated by the verified receipt. The analyzer checks its ID, selector identity and resource commitment. The opaque canonical request commitment is used to correlate the signed evaluations and approval/attempt events. The analyzer cannot reconstruct that commitment from redacted arguments. Configuration identity is the signed gateway commitment. There is no claim that offline analysis independently validates the actual configured host.

## Baseline replay

Replay verifies the bundle against a separately trusted key and optional independently retained checkpoint before analysis. It uses the original compiled contract digest and evaluator semantics version 1. It rebuilds the policy state from the signed initial snapshot, processes authorization and lifecycle events in sequence, and recomputes the pure verdict and reason at the recorded time. It checks budget and confidentiality transitions, reservation identity, exact approval consumption, and the ordering of attempts and outcomes. The final known execution state remains a recorded observation or uncertainty label.

The result is matched, mismatch, or inconclusive. A verified chain with evidence-only capture, missing required input, pre-evidence history, unsupported evaluator semantics, or insufficient checkpoint coverage yields an explicit inconclusive reason. A mismatch is a diagnostic discrepancy in decisions or capture. Verification errors are reported separately from analysis findings. A matched unanchored trace describes the supplied prefix.

## Counterfactual replay

Pass an alternative contract to the same strict compiler. Independent mode projects each recorded pre-request state onto the alternative contract, keeping the recorded time, budget already spent, confidentiality and supported termination. The alternative budget ceiling and lifetime come from the alternative contract. If the alternative budget is already exceeded in an independent projection, evaluation treats it as exhausted. Sequential mode evolves alternative accounting, confidentiality, lifetime and session termination over the recorded request order. Same-contract analysis can carry the matched, verified original approval history. Different contract digests never inherit the original approvals. Independent comparisons retain recorded commitment and request-ID conflicts in the pre-request history. Sequential comparisons track their own history and leave unresolved approval requirements without a grant.

The report shows original and recomputed verdicts, policy reason and effective disposition, consumption, budget and confidentiality. Approvals use exact selector rules under their respective contracts. The first material difference marks the divergence in the recorded sequence. Subsequent sequential comparisons are hypothetical continuations of the supplied inputs. The replay engine generates no new agent actions or tool results. A prior observed result remains an immutable fact in the trace. The alternative execution classification remains hypothetical or unknown.

The offline analysis library depends on core, contract and evidence only. The CLI reads bounded artifacts. Neither baseline nor counterfactual analysis starts a gateway or upstream or sends a request. See [signed evidence](evidence.md).

See [workflow replay](workflow-replay.md) for fixed lifecycle controls and hypothetical policy changes in workflow traces.

## Snapshot-aware replay

Managed evidence reports the immutable bound snapshot, historical administrative denials and final future-context default. Alternatives that require server/tool/action references outside the pinned inventory produce `incompatible_snapshot`. Administrative denials remain observed facts. See [managed configuration](managed-configuration.md).

## Multiple authorization contexts

M9 replay reports recorded and hypothetical decisions with each session,
workflow and pinned snapshot. Independent comparison uses the signed
pre-state. Sequential comparison carries tentative reservations and
confidentiality forward in signed order. Actual execution outcomes remain
historical. Missing policy bodies or metadata yield an inconclusive result.
For a baseline spanning multiple policies, use the contract-set option with
a bounded JSON array of the original YAML source strings. See the [context authority specification](multi-context-authority.md).
