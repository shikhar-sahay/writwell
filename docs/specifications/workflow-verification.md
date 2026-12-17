# Bounded workflow verification

Set `version: 2` in a finite JSON scenario with the same contract, request, time and limit inputs as [version 1](verification.md). The initial state is configured. The checker models create, activate, pause, resume, terminate and expiry using the production transition rules. It tracks lifecycle and reservation revisions, state, approval invalidation, budget and confidentiality in deduplication.

`workflow_dispatch_requires_active` checks that modeled reservations and attempts have an active workflow. `budget_safety` checks the maximum reservation count. `never_dispatch_transfer` can express an operator policy objective for a destination and minimum effective classification independently of how the contract defines clearance. A counterexample can show that a modeled policy permits a transfer intended to be forbidden. Run `writwell verify reproduce --counterexample <file>` to reproduce the exact path.

The bounded search accounts for attempted transitions including blocked and duplicate checks. Resource limits produce inconclusive results. The evaluated finite operations and logical attempts do not prove end-to-end effects, SQLite, cryptography, process schedulers or arbitrary agent behavior. Existing v1 scenarios and counterexamples retain their encoding.
