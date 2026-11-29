-- Every look a character has had: its Armory render cropped to the character (see
-- zesquad_core::render), a PNG of about 100 KB. A render is fetched when the gear changes, or
-- when there's none yet, and kept when it differs from the last one. Blizzard serves a
-- character's render at one URL, so a render not kept here is gone for good. The level is
-- the character's when it was fetched, for captions. Times are Unix seconds.
--
-- No foreign key to `armory`: like snapshots, renders outlive the character's rows.
--
-- TODO: nothing is ever deleted. Move these to object storage with the snapshots once the
-- database gets big (see "Armory snapshots" in docs/design.md).
CREATE TABLE armory_renders (
    id         INTEGER PRIMARY KEY,
    region     TEXT NOT NULL,
    char_key   TEXT NOT NULL,
    fetched_at INTEGER NOT NULL,
    level      INTEGER,
    png        BLOB NOT NULL
) STRICT;

CREATE INDEX armory_renders_by_character ON armory_renders (region, char_key, id);
