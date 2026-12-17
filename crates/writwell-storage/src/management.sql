CREATE TABLE management_head (
    singleton INTEGER PRIMARY KEY CHECK (singleton=1),
    revision INTEGER NOT NULL CHECK (revision>=0),
    state BLOB NOT NULL CHECK (length(state)<=262144)
) STRICT;
CREATE TABLE server_revisions (
    digest TEXT PRIMARY KEY CHECK (length(digest)=64),
    body BLOB NOT NULL CHECK (length(body)<=4096),
    admitted_at INTEGER NOT NULL CHECK (admitted_at>=0)
) STRICT;
CREATE TABLE policy_revisions (
    digest TEXT PRIMARY KEY CHECK (length(digest)=64),
    source TEXT NOT NULL CHECK (length(source)<=65536),
    compiled BLOB NOT NULL CHECK (length(compiled)<=131072),
    admitted_at INTEGER NOT NULL CHECK (admitted_at>=0)
) STRICT;
CREATE TABLE configuration_snapshots (
    digest TEXT PRIMARY KEY CHECK (length(digest)=64),
    policy TEXT NOT NULL REFERENCES policy_revisions(digest),
    body BLOB NOT NULL CHECK (length(body)<=4096),
    admitted_at INTEGER NOT NULL CHECK (admitted_at>=0)
) STRICT;
