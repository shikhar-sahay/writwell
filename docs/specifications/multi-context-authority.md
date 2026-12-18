# Multi-context authorization

M9 implementation and acceptance are tracked in the [live session](../../SESSION.md).

## Authority and enrollment

One gateway process holds the existing exclusive SQLite owner lock. The lock covers the legacy session, the configuration registry, and an explicitly enrolled context authority. All governance commits serialize under that owner. The MCP stdio worker continues to forward one request at a time. Operator requests can progress while an upstream operation is in flight. Cross-process dispatch and distributed database access are outside this boundary.

A session is a durable authorization context with an immutable pinned snapshot, an expiration, a monotonic confidentiality label, and a capped reservation ledger. An optional workflow belongs to exactly one session. Only one workflow per session can be active at a time. A terminal workflow may be replaced with a fresh workflow budget within the same existing session allowance and label. A session with a workflow association requires a valid active workflow for dispatch. A workflow ID, session ID, MCP envelope ID or client metadata name conveys no authority.

For local MCP transport, each enrolled session receives a separately delivered high-entropy capability. The gateway accepts it only in the mediated call's dedicated authentication field. It checks the credential before resolving the session and strips it before any upstream I/O. Clients sharing a stdio peer must protect their own capability and response stream. Operator enrollment, discovery and browser sign-in do not convey a session credential. Legacy standalone dispatch remains available only for legacy mode.

Reuse the existing trusted policy compiler, evaluator, configuration registry, tool binding and process supervisor. The first supported profile uses the owner-configured trusted inventory, with immutable sessions referencing explicitly selected compatible registered snapshots. A running generation can supply only matching admitted server revisions. Changes to desired configuration affect future contexts without replacing the authority of existing contexts.

## Accounting and revocation

A reservation spends one unit at every applicable level, namely workflow, parent session and owner. Session budget is capped by the immutable compiled policy. Owner-wide transfer checks also apply the highest monotonic confidentiality label among this owner's contexts to shared destinations. Within this boundary a replacement workflow cannot reduce a label or restore spent capacity. Shared filesystem effects, external agent memory and tools outside the gateway remain operator and deployment trust assumptions.

An approval is a one-use commitment to the exact request, session, optional workflow, snapshot, designated server revision and process generation, principal authority revision and an explicit expiration. Principal role or scope changes, session suspension or revocation, workflow revocation, and server disable invalidate inapplicable grants. Existing reservations remain charged. A final permit checks the governing revisions again. Revocation committed before the final attempt prevents that attempt. A committed attempt can finish and its side effects may be uncertain.

## Operator permissions

| Role | Allowed scope |
| --- | --- |
| Owner administrator | Bootstrap and manage principals, operator sessions, trusted registry, contexts, workflow lifecycle, grants, and evidence under the owner. |
| Security operator | Inspect assigned contexts, operate their workflows, review exact scoped requests, and access evidence filtered to those scopes. |
| Read-only auditor | Inspect authorized metadata and scope-filtered evidence. |

Unspecified actions are denied. Existing local bootstrap credentials are owner-level and must remain available only through trusted local startup. Scoped authentications require a separate credential and durable principal identity and revision. A browser authentication cookie ties to the server-resolved identity and remains subject to exact Host and Origin, CSRF, expiry and current authority checks.

## Persistence and trust

The next SQLite migration adds versioned authority state beneath the existing owner. The historical schema, original signing material and receipt bytes remain available. Migrating a historical workspace grants no new authority without explicit enrollment. Commit context decisions, complete accounting, and ordered evidence atomically. Recovery preserves unknown outcomes and does not dispatch them again. Evidence uses versioned typed context witnesses and the existing keyed chain. Offline replay verifies scope and ordering, and reports insufficient metadata for unsupported reconstruction.

Managed executable identity consists of the configured executable SHA-256 plus explicitly selected local inputs. For interpreted servers, record the entrypoint and any declared files such as a lockfile. Verification never launches a file. The process supervisor validates expected identities at its launch boundary. Admission fixes the commitments in the immutable server revision. Trusted local files and their enclosing directories must be protected from untrusted modification. Portable pathname validation and spawning leave a check-to-execution interval. Interpreter modules, dynamic libraries and data outside declared inputs remain outside the assurance.

## Initial bounds

Target eight sessions, sixteen historical workflow identities, sixteen principals, four concurrently authenticated operator actions and one active governed stdio dispatch. Preserve the stricter existing upstream, evidence record, revision, JSON and SQLite bounds. Never recycle a context identifier to satisfy capacity. Checkpoint and offline export continue to require independent key and checkpoint trust.
