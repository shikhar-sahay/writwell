# Execution evidence

Status **provisional**. M1 implements SHA-256 contract digests via a versioned canonical encoding. Receipt signing, storage and verification are planned for M4.

## Encoding

Plan a strict schema `writwell.receipt/v1alpha1` and UTF-8 JSON canonicalization using [RFC 8785](https://www.rfc-editor.org/rfc/rfc8785). Reject duplicate keys and non-interoperable numeric values. Represent sequence numbers outside the safe JSON integer range as decimal strings with a fixed grammar. Digest input uses domain-separated, versioned encodings of normalized requests, compiled contracts and receipt envelopes. SHA-256 identifies those encodings and Ed25519 is the planned signature algorithm.

Each record contains its version, session ID, monotonic sequence, predecessor record digest, contract digest, normalized request digest, tool binding and schema fingerprint, safe decision inputs, a typed event and key identifier where applicable. The session start binds genesis to the session and contract. Decision records specify allow, deny, approval-required or evaluation error with reason codes. A separate outcome references the decision and covers upstream result, protocol error, timeout or unknown-after-dispatch. A decision can exist without an outcome. Approval evidence records the bound request, nonce reference, operator identity reference, expiry and consumption event without exporting reusable credentials.

## Verification and privacy

Sign checkpoints over session ID, last sequence, chain digest, format version and signing key ID. Verification recomputes the chain and verifies checkpoint signatures using out-of-band trusted public keys. Verify continuity against the independently retained checkpoint expected by the recipient. Key rotation needs an owner-controlled trust update, or an explicit signed transition anchored to a previously trusted key. Keep the private key separate from exported data and file permissions under operator control. Key IDs identify keys and confer no trust on their own.

Default exports carry minimal typed fields. Raw arguments, tool output and credentials remain outside the default receipt. Redaction is defined before canonical hashing; a verifier can attest only to the stored representation unless a separately authorized input is supplied. Low-entropy secrets can remain guessable from ordinary digests. Exclude sensitive values or use a reviewed commitment design.

A valid chain can be rewritten by an actor with control of storage unless a trusted external anchor constrains its history. A checkpoint covers its known prefix. Records after it can disappear, and rollback to a preceding valid checkpoint is detectable only when the verifier knows a later expected checkpoint or sequence. A signature attests what the signer recorded under its key assumptions. It cannot prove an upstream side effect or cover activity outside mediation.
