# Durable authorization state

Each gateway has one operator-initialized SQLite database and one authorization session. `writwell storage init --config <path>` creates the private state directory, schema and session. It starts the absolute contract lifetime and returns session state and the SQLite version. `writwell gateway serve` reopens the same session. It requires an existing compatible database and an initialized operator credential. A different security context requires a deliberately initialized new state directory.

## Data model and compatibility

The version-1 schema contains migration history, session state, one local operator authority, requests and approval events. Strict tables, uniqueness and foreign keys enforce the singleton session, valid stored states, one normalized request digest per session and one execution reservation per revision. A checked schema checksum and application identifier identify the migration. Startup verifies the schema definition, version, full SQLite integrity and foreign keys. It also checks that counted reservations and highest classification agree with the session counters.

The initial 0-to-1 migration commits its schema, checksum, application ID and user version together. M4 adds the version-2 receipt and chain-head tables. Explicit M3 migration preserves operational history and atomically establishes the signed activation boundary. An unsupported schema version, altered schema, database corruption, incompatible identity or incomplete initialization blocks startup. Future migrations require a forward migration implementation. An interrupted initialization can leave a private directory or an incomplete database, which remains unusable. Preserve that directory for inspection and deliberately choose a separate path for fresh initialization.

Session identity binds the canonical contract digest and effective gateway configuration SHA-256. The configuration digest uses sorted JSON of validated settings and binds the configured session, upstream executable paths, argument vectors, working directories, exposed bindings, schema pins, resource extraction, flow metadata and durable limits. It also incorporates the values of explicitly inherited upstream environment variables without retaining those values. Paths are host-local. Reviewed executable behavior remains an operator trust assumption.

## Ownership and durability

A gateway keeps an exclusive OS file lock on the private directory's `.writwell-owner` for the lifetime of its database access. A second gateway or offline credential mutation cannot acquire the lock. Process termination releases ownership. The lock has no timeout lease that can admit a second live owner. Keep the directory and lock file in place on a local filesystem that supports SQLite WAL and operating-system file locks.

On Unix, the state directory has mode 0700 and state files use 0600. Existing managed paths with group or other mode access are rejected. On Windows, initialization uses the current user SID and the system `icacls` utility to apply an owner-only inheritable ACL before creating the database and credential. Keep the state directory and its ACL protected. Symlinks and reparse points at managed files and the state directory are rejected. Administrators and programs with the same OS account can act outside this boundary.

Rusqlite 0.43.0 bundles SQLite 3.54.1. Connections verify WAL, `synchronous=FULL`, foreign keys, and trusted-schema restrictions. SQLite write contention waits at most 300 ms per busy operation. Database pages and request record counts are bounded. Protected state includes the companion WAL and shared-memory files when present. Application crash recovery depends on filesystem locks, synchronization support, and honest storage acknowledgments. A process-kill test establishes application-level behavior. Hardware loss, malicious database modification, filesystem rollback, and restore from stale backup remain separate threats. [SQLite WAL](https://sqlite.org/wal.html) · [SQLite durability pragmas](https://sqlite.org/pragma.html#pragma_synchronous)

## Transaction and clock

A `BEGIN IMMEDIATE` transaction reads the bound session and its revision, updates the persistent time high-water mark, expires applicable challenges and invokes the existing pure evaluator. A reservable request increments budget, advances revision, raises confidentiality monotonically, consumes an applicable grant and records execution intent in the same commit. The gateway creates no dispatch permit before commit. A second transaction records the attempt after rechecking expiry, termination and revision. Neither transaction waits for operator input or an upstream response.

Wall time is sampled when the gateway starts and advances with monotonic elapsed time. A time before the stored high-water mark fails closed across restarts. A terminal session stays terminal. Expiry and explicit termination advance the revision and expire outstanding challenges. Closing the gateway releases the owner while preserving the session. An authenticated operator can terminate it permanently.

The ledger retains canonical digests, action labels, resource labels, argument names, approval and execution states, and timestamps. Full argument values and results are absent from the database. Resource and argument names can still reveal information. An ordinary SHA-256 digest offers no confidentiality for guessable input. Signed evidence commits with each security transition. Startup checks the signed chain and reconciles recorded session and covered request fields against operational state. See [signed evidence](evidence.md).

See [approval authority](approval-authority.md) and [execution recovery](execution-recovery.md).

M7 v3 adds [workflow lifecycle](workflow-lifecycle.md) state under the same exclusive SQLite owner. Standalone history remains standalone and keeps its signed receipts.
