# Replay and invariant verification

Status **provisional**. M1 provides the pure evaluator for future replay and bounded exploration. Both verification workflows are planned for M4.

## Counterfactual replay

Use the same compiled contract semantics as live evaluation over an ordered, verified trace. Inputs are normalized requests, starting session state, policy and catalog revisions, and recorded external inputs such as time and approval evidence. The replay evaluator has no tool transport. Reconstruct the observed evaluation under its original contract first. Reject incomplete, contradictory or unsupported evidence for any claim that requires it.

Compare each supported transition under an alternative revision. Report the first differing decision or reservation and include the sequence, normalized request reference, state inputs and reason codes. Once dispatch diverges, later recorded tool effects or agent inputs may depend on the original decision. Stop faithful comparison there or mark subsequent supplied inputs explicitly hypothetical and state the assumptions used. Approvals bound to the original contract cannot be silently reused. Replay evaluates supplied inputs under changed policy and cannot predict a real agent's changed behavior.

## Bounded exploration

Model dispatch count, finite tool and resource labels, approval lifecycle, decision and reservation as finite transitions. Use a deterministic enumeration order over supplied actions and configured time buckets. Explore to explicit depth and state limits and report the model version, input alphabet, limits and any incomplete exploration. The initial invariants are dispatch count within budget and absence of dispatch for an exact selector.

A counterexample contains the violated invariant, initial state and ordered transitions, each with proposed input, decision and resulting state. A successful result says that no violation was found in the fully explored bounded model. Exhausted search limits produce an inconclusive result. Transport behavior, host access, upstream internals and unmodeled concurrency are outside the claim. Use integration tests to review the model-to-runtime assumptions before publishing any security guarantee.
