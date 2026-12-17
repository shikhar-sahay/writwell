# Workflow replay

Replay verifies the bundle and supplied trust inputs before analysis. When captured with `storage init --capture-replay`, a workflow replay preserves signed operation order, workflow transitions and observed execution outcomes. Original policy decisions use the common contract evaluator and reservation counter logic. Lifecycle denials are fixed by the recorded controls and reported separately from policy evaluations.

Independent mode re-evaluates against the observed context. Sequential mode retains hypothetical budget and confidentiality state after first material divergence. Workflow controls remain those in the record. Grants issued under a different contract digest do not transfer to the alternative. A policy comparison cannot establish that a hypothetical action executed or that the external environment would have behaved the same way.

Missing authorization metadata, missing checkpoint coverage and pre-evidence history retain their existing inconclusive statuses. Neither replay nor the verifier has a dispatch interface. See [replay](replay.md) and [workflow evidence](workflow-evidence.md).
