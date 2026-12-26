# Writwell technical mastery programme

Study the frozen M11 implementation at `f661e41df739d17ca876fdd0ff0af87cea8ee1cb`. The [initial release scope](../release/initial-scope.md) explains which capabilities are supported. Personal study and isolated synthetic runs are within scope. External evaluation, distribution and publication remain on HOLD under the [owner authorization record](../release/preview/authorization.md).

Start with [WT-01 Session 1](WT-01.md#session-1--what-writwell-actually-is). Use the [repository map](repository-map.md) as a reading guide and keep personal notes outside version control.

The [owner walkthrough](owner-walkthrough.md) connects the current synthetic launcher and demonstration to each architecture stage. The archived M11 study reference remains useful for historical comparisons.

## Four learning phases

| Suggested week | Study | Demonstrate before progressing |
| --- | --- | --- |
| 1 · WT-01 Architecture and product fundamentals | Agents, MCP, Rust workspace, contracts, gateway, workstation, basic evidence and deployment boundaries. | Start and clean up the synthetic environment, explain the product and trace an allowed or denied call. |
| 2 · WT-02 Authorization and security engineering | Authentication and authorization, reference monitors, default deny, least privilege, compilation and deterministic evaluation, approvals, budgets and labels, context and workflow scope, operator grants, revocation, configuration integrity, dispatch permits and threat modeling. | Write and evaluate a synthetic policy. Explain each verdict and identify the live checks still required before dispatch. |
| 3 · WT-03 Cryptography, persistence and verification | Hashes, canonical serialization, HMAC authentication, Ed25519 and trust in a signing identity, receipt chains and checkpoints, SQLite transactions and WAL, durable accounting, crash recovery, replay and finite exploration. | Verify a synthetic bundle with a trusted key and checkpoint. Explain transaction boundaries, unknown outcomes, hypothetical replay and the limits of bounded results. |
| 4 · WT-04 Source-code mastery and defensive evaluation | Rust ownership and borrowing, errors, serialization, concurrency, process supervision and transports. Read defensive tests, dependency reviews, CI and packages. Interpret performance measurements and practice presenting the architecture and answering interview questions. | Trace a request across modules, identify the evidence supporting a documented property, and explain one assumption and one limitation in a technical discussion. |

The weeks are a pacing suggestion. Advance after demonstrating the practical outcome.

## Lesson and practice method

Set a learning objective and cover prerequisites. Explain the idea in plain language, connect it to Writwell's implementation, then read the indicated source and symbols. Try the guided exercise and answer the conceptual questions in your own words. Attempt the independent task before asking for a solution. Review observations with the instructor, use hints as needed and check the completion criteria together. The owner performs the learning exercises. The instructor can help diagnose setup blockers.

Keep practical work in fresh, disposable synthetic workspaces. Use the bundled fixture and a local browser. Keep credentials, signing material, databases and raw evidence local. Use the existing [operator guide](../workstation.md) and [synthetic setup](WT-01.md#session-3--operate-the-synthetic-product). Treat regression tests as evidence for the behavior they exercise, and use the [threat model](../security/threat-model.md) to identify the assumptions behind each claim.

## Local learning record

In a personal file outside the repository, record the session, what you did yourself, the observation or source reference supporting your explanation, unresolved questions, hints used and the next skill to practice. Leave assessments open until you have demonstrated them. Keep personal answers and assessments out of repository history.
