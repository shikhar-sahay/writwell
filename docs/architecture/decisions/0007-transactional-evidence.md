# 0007. Commit signed evidence with authorization state

## Status

Accepted for M4.

## Decision

Use a domain-separated canonical JSON evidence chain and Ed25519 with one explicitly enrolled signing identity per durable database. Store each required receipt and its head in the transaction that establishes the authorization, approval, execution or recovery state. Exports use the exclusive owner protocol and an independent verifier requires explicit key trust. Independently retained checkpoints are optional external anchors. Deployments with M3 state use an explicit migration that marks earlier history unsigned.

Keep replay capture opt-in and limited to derived authorization metadata. Separate portable verification and replay from upstream-capable crates. Use deterministic breadth-first exploration to check finite scenarios over the actual contract evaluator and reservation accounting.

## Consequences

Evidence write failures can reduce gateway availability because security transitions roll back. The chain can authenticate a valid prefix without an independent checkpoint. Local signer compromise and malicious gateway assertions remain outside the trust guarantee. In-place key rotation remains unsupported. Replay cannot recover redacted fields, and the bounded model does not cover host side effects. See the [evidence format](../../specifications/evidence.md) and [bounded verification](../../specifications/verification.md).
