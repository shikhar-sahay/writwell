CREATE TABLE workflows (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    id TEXT NOT NULL UNIQUE,
    session_id TEXT NOT NULL UNIQUE REFERENCES sessions(id),
    status TEXT NOT NULL CHECK (status IN ('configured','created','active','paused','terminated','expired')),
    revision INTEGER NOT NULL CHECK (revision >= 0),
    updated_at INTEGER NOT NULL CHECK (updated_at >= 0)
) STRICT;
