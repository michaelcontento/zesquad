-- Every version of a character's Armory documents fetched so far, so its history (gear, talents,
-- levels over time) can be looked at later. A row is written when an endpoint's JSON differs
-- from its last snapshot, so unchanged refreshes add nothing. Times are Unix seconds.
--
-- No foreign key to `armory`: snapshots outlive the character's rows.
--
-- TODO: nothing is ever deleted. Expire old snapshots or move them to object storage once the
-- table gets big (see "Armory snapshots" in docs/design.md).
CREATE TABLE armory_snapshots (
    id         INTEGER PRIMARY KEY,
    region     TEXT NOT NULL,
    char_key   TEXT NOT NULL,
    endpoint   TEXT NOT NULL,
    fetched_at INTEGER NOT NULL,
    body       TEXT NOT NULL
) STRICT;

CREATE INDEX armory_snapshots_by_character ON armory_snapshots (region, char_key, endpoint, id);

-- What's stored now is the first snapshot.
INSERT INTO armory_snapshots (region, char_key, endpoint, fetched_at, body)
SELECT d.region, d.char_key, d.endpoint, COALESCE(a.fetched_at, 0), d.body
FROM armory_documents d JOIN armory a ON a.region = d.region AND a.char_key = d.char_key;
