# Signed evidence format

The gateway records version-1 evidence for mediated authorization transitions. An evidence chain covers one initialized SQLite database, authorization session, canonical contract digest and effective gateway configuration. Its signing key and replay capture choice are fixed at activation. Each receipt is a gateway assertion. A trusted signature authenticates its origin and bytes. The gateway, its signing key and the external system remain separate trust boundaries.

## Events

| Event | Signed payload |
| --- | --- |
| Activation | Fresh session creation or explicit migration from unsigned M3 history, initial or inherited session state, replay capture choice. |
| Session | Termination, expiration, operator enrollment or operator credential rotation, with the resulting session state. |
| Authorization | Gateway request ID, canonical request and resource commitments, trusted server, tool, action and schema, evaluator verdict and reason, operational disposition, pre- and post-state, and associated approval and reservation identifiers where applicable. |
| Approval | Original gateway request ID and commitment, expiration and lifecycle transition. Pending and consumed events precede their associated authorization receipt in the same commit. |
| Execution | Original reservation ID, request commitment, reservation revision and attempt, observed result classification, protocol failure, timeout, cancellation, connection uncertainty, stop before send or recovered uncertainty. |

A committed attempt means a send is permitted and may occur. Observed success and tool error require an actual checked upstream result. A recovered operation has an unknown result. Malformed frames, unbound tools rejected before evaluation, unauthenticated traffic, discovery traffic and rolled-back security transitions remain outside the signed trail. The sequence number together with chain identity identifies an event.

## Encoding

Every artifact is strict UTF-8 JSON. Unknown fields, duplicate object keys after unescaping, invalid identifiers and malformed fixed-width hexadecimal fields are rejected. JSON input may vary in whitespace and object order. Canonical encodings use compact JSON, recursively sort object keys by UTF-8 byte order, and preserve array order. Non-ASCII characters are emitted directly. Quote and backslash use JSON escapes. Control characters use the standard short JSON escapes where available and lowercase four-digit escapes otherwise. Unicode code points are preserved without normalization. Numeric fields are bounded domain integers serialized in decimal with no exponent, leading zeroes, plus sign, or fraction. Signed evidence uses byte arrays encoded as fixed-width lowercase hexadecimal strings. Absent optional payload values encode as JSON null. Enumeration strings are lowercase snake case in the v1 schema. Resource labels and semantic identifiers retain case.

The format is narrower than RFC 8785. Its integer representation and UTF-8 key ordering are specified here. Every commitment uses SHA-256 over the ASCII domain name, one zero byte, and exactly one raw byte string or canonical JSON value.

| Domain | Bytes after delimiter |
| --- | --- |
| `writwell.evidence.key-id.v1` | Raw 32-byte Ed25519 public key |
| `writwell.evidence.genesis.v1` | Canonical array of chain ID, security context and key ID |
| `writwell.evidence.event.v1` | Canonical event |
| `writwell.evidence.receipt-signature.v1` | Canonical receipt body containing version, chain, sequence, previous link, timestamp, key ID, context and event commitment |
| `writwell.evidence.link.v1` | Canonical complete receipt, including signature and event |
| `writwell.evidence.checkpoint.v1` | Canonical checkpoint body |
| `writwell.evidence.manifest.v1` | Canonical bundle manifest |
| `writwell.evidence.resource.v1` | Canonical resource label |
| `writwell.durable-request.v1` | Existing M3 canonical request envelope with selector, flow, alias, schema and full validated arguments. Its raw arguments are available only while generating the commitment. |

Receipts and checkpoints use ordinary Ed25519 over a 32-byte domain-separated digest message. This operation uses the library's `verify_strict`. The pinned `ed25519-dalek` 3.0.0 disables default features and enables `zeroize`. Storage generates a seed using the existing OS CSPRNG. There is no batch verifier, prehash variant or externally supplied signature algorithm. Key and manifest objects identify the supported pair as `ed25519+sha256`.

The known-answer tests cover the RFC 8032 TEST 1 public key, UTF-8 canonicalization and a SHA-256 vector independently computed by Node. The real workflow independently recomputes the first event commitment and checks its Ed25519 signature using Node's crypto implementation.

## Activation, storage and privacy

`storage init --config <path>` explicitly creates the protected signing identity with the session. `storage migrate --config <path>` explicitly upgrades a compatible M3 database under its owner lock, preserves operational rows, and signs a migration-time assertion. The v1 M3 schema and checksum remain unchanged. The v2 schema, head and migration activation receipt commit together. Pre-activation records have no contemporaneous signatures. An interrupted migration can reuse its protected staged identity when the owner reruns the explicit migration. A missing or mismatched key on activated state blocks startup. A running gateway uses the verified in-memory signing identity.

The private key file lives in the protected state directory with the M3 access controls. Seed buffers and the signing key use zeroization. The public-key command can export a separate trusted-key artifact. In-place signing-key rotation is unsupported. The CLI rejects `evidence rotate-key` explicitly. To transition, stop the gateway, export and independently retain the old key and latest checkpoint, preserve the previous protected database and evidence, and deliberately initialize a new state directory and trust the new key by a separate operator action. This starts a distinct session and chain and establishes no automatic continuity with the old one. Operators must account for previous authorizations and uncertain effects before reinitializing capacity.

SQLite mutations, receipt creation, insertion and cryptographic head advancement occur within the same `BEGIN IMMEDIATE` transaction. A permit is issued only after authorization and its receipts commit. A separate transaction commits the signed attempt before the only upstream tool-call write. Outcome or recovery evidence uses the same transaction as its authoritative state. A failed outcome commit leaves the previous attempt and triggers live dispatch quarantine. Recovery never invents an outcome or retries an operation.

Capture defaults to evidence-only. It excludes raw arguments, results, resource labels, filesystem paths, environment values, and credentials from portable exports. Trusted server, tool and action labels, identifiers, context commitments and resource commitments can still reveal operational information. Guessable values can be inferred from some commitments. The optional replay capture stores normalized resource and flow metadata within signed events. Use a protected output destination. On Windows exported files inherit permissions from the chosen directory. See [trace replay](replay.md).

The receipt limit is 4,096 canonical bytes and the chain limit is 16,384 receipts. The bundle byte limit is 67,112,960 and the common parser enforces depth 32 and a bounded node count. Reaching storage or evidence capacity fails closed. Full exports use one consistent SQLite snapshot and require the gateway to be stopped. V1 accepts genesis-to-head contiguous bundles only. A shorter valid prefix can be verified using its own range manifest. Unsupported, invalid and incomplete inputs have separate results.

## Checkpoints and independent trust

A checkpoint signs its version, algorithm, chain ID, exact sequence and head commitment, creation timestamp and signing-key ID. The offline verifier takes the trusted public key from an explicit separate input. The bundle's key must agree and cannot establish trust by itself. The verifier checks its key identity, genesis, sequence, previous links, event commitments, signatures and manifest head.

Retain the trusted public key and checkpoint independently of the gateway and its mutable state, such as on an operator workstation or separate offline storage. The verifier takes a checkpoint via a separate argument. A valid unanchored prefix does not establish completeness. A separately retained later checkpoint detects suffix loss and produces `valid_prefix_incomplete_checkpoint` with exit code 4. A verified checkpoint establishes coverage through that sequence only. A valid signature cannot establish objective upstream truth, host containment, the absence of unmediated operations, hardware power-loss behavior, or exactly-once execution.

See [execution recovery](execution-recovery.md) and the [threat model](../security/threat-model.md).

For workflow chain kinds, see the [versioned workflow evidence specification](workflow-evidence.md).

## Managed configuration records

The managed activation and versioned management records extend the existing evidence chain. The verifier reconstructs the registry and rejects invalid revisions, invalid binding, false administrative denials, or attempts on a disabled or superseded authorization epoch. Management receipts expose commitments and typed identifiers. Configured executable arguments, environment values and policy source are excluded. An independent checkpoint remains necessary to detect omitted suffixes. See [managed configuration](managed-configuration.md).

## Transport metadata

Scoped HTTP evaluations add ingress to the signed context transition. Remote server revisions include the admitted endpoint commitment and trust class. See the [transport evidence boundary](streamable-http.md#offline-analysis-and-workstation). Omitted stdio fields preserve historical encoding.

## Multi-context receipts

M9 records typed ContextV1 transitions in the existing ordered receipt chain.
The verifier reconstructs lifecycle, issuer, request and shared accounting
continuity with the production reducer. See the
[context authority specification](multi-context-authority.md#persistence-and-trust) for scope and checkpoint assumptions.
