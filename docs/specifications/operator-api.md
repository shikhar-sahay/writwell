# Local operator API

The workstation serves its production React application and versioned JSON API on one IPv4 loopback origin. The gateway remains the exclusive SQLite owner. The HTTP process reads and changes live state through the existing authenticated operator socket. Request inputs never select an executable, filesystem path, SQL expression, or dispatch operation. See the [owner boundary decision](../architecture/decisions/0008-workstation-owner-boundary.md) and [OpenAPI contract](operator-api.openapi.json).

## Authentication and responses

The trusted workstation terminal issues a random single-use pairing code with a two-minute lifetime. POST `/api/v1/auth/bootstrap` exchanges that code for one HttpOnly session and an in-memory CSRF proof. The operator expires after 30 minutes and can sign out earlier. Start a fresh workstation instance to obtain a new code. The browser receives neither the gateway operator credential nor the signing key.

GET returns JSON, a typed download, or SSE. POST requires the exact workstation Origin and, after login, a valid `X-Writwell-CSRF` proof. Requests use JSON. Application errors use an `error` object with `code`, `message`, and `fields`. Times are Unix seconds. Status 401 protects missing or expired sessions, 403 rejects origin, CSRF or confirmation, and 409 identifies stale or ineligible actions. Status 413 covers size and export limits, and 429 covers admission or job capacity.

## Operations

| Scope | Routes under `/api/v1` |
| --- | --- |
| Browser authority | POST `/auth/bootstrap`, GET `/auth`, POST `/auth/logout` |
| Runtime | GET `/runtime`, GET `/settings`, GET `/events` |
| Sessions and requests | GET `/sessions`, GET `/sessions/{id}`, GET `/requests`, GET `/requests/{id}`, POST `/sessions/{id}/terminate` |
| Workflow | GET `/workflow`, POST `/workflow/{id}/transition` |
| Contracts | GET `/contracts/active`, POST `/contracts/validate`, POST `/contracts/compare` |
| Approvals | GET `/approvals`, GET `/approvals/{id}`, POST `/approvals/{id}/review` |
| Evidence | GET `/evidence/receipts`, GET `/evidence/receipts/{sequence}`, GET `/evidence/key`, GET `/evidence/checkpoint`, GET `/evidence/bundle` |
| Model and analysis | GET `/verification/example`, POST `/jobs`, GET `/jobs/{id}`, POST `/jobs/{id}/cancel` |

A browser approval submits challenge ID, exact commitment, reviewed session revision, decision and the applicable typed confirmation. The gateway checks eligibility, expiry, digest, and revision in the authoritative transaction. An agent must separately resubmit the exact call. Session termination requires the reviewed revision and `TERMINATE <id>`.

The runtime describes the bound session, whether active or terminal, and its stored history from the configured database. Request and approval pages contain up to 15 rows, ordered by descending creation time and request ID as tie break. Evidence reads up to eight ascending receipts and supports exact event kind, request, session, authorization verdict and execution outcome filters and inclusive Unix-second time bounds. Browser exports use a captured head and verify the resulting chain. Live export is bounded to 512 receipts. The offline CLI supports the larger M4 format. Keep exported checkpoints separately.

Workflow mutations use the current workflow revision and the authenticated operator session, exact Origin and CSRF proof. Termination also requires the phrase `TERMINATE <id>`. The response contains committed lifecycle state. A workflow transition appends a receipt and advances the same evidence head observed by the event stream.

## Updates and jobs

Authenticated SSE sends committed sequence and revision changes, connection state, and heartbeats. Reconnect refreshes bounded durable reads. An event notification carries no full arguments or results. Observed upstream health is timestamped from catalog discovery and later traffic. Idle processes can change after the last observation. Owner-authenticated `GET /runtime` includes `latest.operations` when connected. Its `writwell.runtime-observations/v1` model includes uptime, readiness, fixed process counters and the latest 32 observations. It is separate from durable context counts and the evidence chain. The scoped context API does not return these owner observations. [Operational maintenance](operational-maintenance.md)

Uploads are limited to 8 MiB including JSON framing. The service admits 12 active requests and four streams. Six analysis records and two blocking workers bound analysis. Completed records are retained for up to ten minutes and may be evicted sooner. Queued jobs can be cancelled. A running computation continues to its bound and its result is discarded if cancelled. Analysis jobs are session-scoped and have no upstream dispatch interface.

## Managed configuration

Authenticated reads are `GET /api/v1/management` and `GET /api/v1/management/policies/{digest}`. Exact Origin and CSRF checks apply to `POST /api/v1/management/{change,policy,validate-server,compare,preview}`. Requests carry typed operation inputs and mutation requests include the expected registry revision. Stale or invalid state returns a conflict. Disable, retire, activate, rollback and bind require exact target-bound confirmation. The browser cannot admit executable launch settings. See [managed configuration](managed-configuration.md).

## Authorization contexts

The opt-in M9 surface uses GET /api/v1/contexts to return committed
sessions, workflows, review states and a bounded window of recent decisions.
Owner-only metadata includes principals, login status and the committed
evidence head. Scoped operator credentials limit both reads and mutations.
Use POST /api/v1/contexts with the exact observed revision, typed change and
confirmation phrase. Existing Origin, CSRF and cookie controls apply.
Trusted CLI provisioning creates credentials outside the browser. A scoped
workstation exposes only its own authority view and authentication endpoints.
See [scoped roles](multi-context-authority.md#operator-permissions).
