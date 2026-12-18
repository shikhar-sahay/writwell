CREATE TABLE context_head (
    singleton INTEGER PRIMARY KEY CHECK (singleton=1),
    state BLOB NOT NULL CHECK (length(state)<=262144)
) STRICT;
CREATE TABLE context_login_keys (
    id TEXT PRIMARY KEY CHECK (length(id)=64),
    key BLOB UNIQUE NOT NULL CHECK (length(key)=32)
) STRICT;
