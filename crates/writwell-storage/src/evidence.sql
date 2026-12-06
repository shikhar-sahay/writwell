CREATE TABLE evidence_head (
    singleton INTEGER PRIMARY KEY REFERENCES sessions(singleton) CHECK(singleton=1),
    chain BLOB NOT NULL CHECK(length(chain)=32),
    key_id BLOB NOT NULL CHECK(length(key_id)=32),
    capture INTEGER NOT NULL CHECK(capture IN (0,1)),
    sequence INTEGER NOT NULL CHECK(sequence BETWEEN 0 AND 16384),
    commitment BLOB NOT NULL CHECK(length(commitment)=32)
) STRICT;

CREATE TABLE evidence_receipts (
    sequence INTEGER PRIMARY KEY CHECK(sequence BETWEEN 1 AND 16384),
    receipt BLOB NOT NULL CHECK(length(receipt) BETWEEN 1 AND 4096)
) STRICT;
