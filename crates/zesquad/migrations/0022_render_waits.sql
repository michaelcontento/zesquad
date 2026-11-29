-- Blizzard redraws a character's render some time after logout, not at it, so the render
-- fetched when new gear shows up can still be the old look. A wait says the character's
-- render is behind: the sync checks it again on every refresh until it's drawn at or after
-- `since` (the login of the session that changed things, Unix seconds), or gives up at
-- `until`. `last_modified` is the render's Last-Modified header, sent back as
-- If-Modified-Since.
CREATE TABLE render_waits (
    region        TEXT NOT NULL,
    char_key      TEXT NOT NULL,
    since         INTEGER NOT NULL,
    until         INTEGER NOT NULL,
    last_modified TEXT,
    PRIMARY KEY (region, char_key)
) STRICT;

-- Discord cards posted while the character's render was behind, to edit in the new look once
-- it's there: the webhook's path, the message Discord made, and the JSON it was posted with.
-- Dropped once edited, or when the wait gives up.
CREATE TABLE stale_cards (
    id         INTEGER PRIMARY KEY,
    region     TEXT NOT NULL,
    char_key   TEXT NOT NULL,
    webhook    TEXT NOT NULL,
    message_id TEXT NOT NULL,
    body       TEXT NOT NULL
) STRICT;

CREATE INDEX stale_cards_by_character ON stale_cards (region, char_key);
