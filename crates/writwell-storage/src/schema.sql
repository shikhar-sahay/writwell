CREATE TABLE migrations (
    version INTEGER PRIMARY KEY CHECK (version > 0),
    checksum BLOB NOT NULL CHECK (length(checksum) = 32)
) STRICT;

CREATE TABLE sessions (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    id TEXT NOT NULL UNIQUE,
    contract TEXT NOT NULL CHECK (length(contract) = 64),
    configuration BLOB NOT NULL CHECK (length(configuration) = 32),
    created_at INTEGER NOT NULL CHECK (created_at >= 0),
    expires_at INTEGER NOT NULL CHECK (expires_at > created_at),
    last_seen INTEGER NOT NULL CHECK (last_seen >= created_at),
    terminated_at INTEGER CHECK (terminated_at IS NULL OR terminated_at BETWEEN created_at AND last_seen),
    revision INTEGER NOT NULL DEFAULT 0 CHECK (revision >= 0),
    budget INTEGER NOT NULL CHECK (budget BETWEEN 1 AND 100000),
    consumed INTEGER NOT NULL DEFAULT 0 CHECK (consumed BETWEEN 0 AND budget AND revision >= consumed),
    classification INTEGER NOT NULL DEFAULT 0 CHECK (classification BETWEEN 0 AND 3)
) STRICT;

CREATE TABLE authority (
    singleton INTEGER PRIMARY KEY REFERENCES sessions(singleton) CHECK (singleton = 1),
    role TEXT NOT NULL CHECK (role = 'operator'),
    verifier BLOB NOT NULL CHECK (length(verifier) = 32)
) STRICT;

CREATE TABLE requests (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(id),
    digest BLOB NOT NULL CHECK (length(digest) = 32),
    selector TEXT NOT NULL CHECK (length(selector) <= 1024),
    flow TEXT NOT NULL CHECK (length(flow) <= 256),
    argument_names TEXT NOT NULL CHECK (length(argument_names) <= 4096),
    fingerprint TEXT NOT NULL CHECK (length(fingerprint) = 64),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL CHECK (updated_at >= created_at),
    approval TEXT NOT NULL CHECK (approval IN ('none','pending','approved','denied','expired','revoked','consumed')),
    approval_expires INTEGER CHECK (approval_expires IS NULL OR approval_expires > created_at),
    phase TEXT NOT NULL CHECK (phase IN ('unreserved','rejected','reserved','attempted','success','tool_error','protocol_error','timed_out','cancelled_unknown','connection_unknown','recovered_unknown','stopped_before_send')),
    revision INTEGER CHECK (revision > 0),
    reason TEXT,
    CHECK ((approval = 'none') = (approval_expires IS NULL)),
    CHECK ((phase IN ('unreserved','rejected')) = (revision IS NULL)),
    CHECK (approval IN ('none','consumed') OR phase = 'unreserved'),
    CHECK (approval <> 'consumed' OR revision IS NOT NULL),
    UNIQUE(session_id, digest),
    UNIQUE(session_id, revision)
) STRICT;

CREATE TABLE approval_events (
    request_id TEXT NOT NULL REFERENCES requests(id),
    state TEXT NOT NULL CHECK (state IN ('pending','approved','denied','expired','revoked','consumed')),
    actor TEXT NOT NULL CHECK (actor IN ('gateway','operator')),
    at INTEGER NOT NULL,
    PRIMARY KEY (request_id, state)
) STRICT;
