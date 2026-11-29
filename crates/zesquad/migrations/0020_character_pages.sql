-- The id in a character's page URL (/s/{squad}/c/{page_id}): random, so pages can't be counted
-- or guessed from the row ids, and different in every squad the character is in. 16 hex
-- digits (64 random bits); set on insert.
ALTER TABLE characters ADD COLUMN page_id TEXT;

UPDATE characters SET page_id = lower(hex(randomblob(8)));

CREATE UNIQUE INDEX characters_by_page_id ON characters (page_id);
