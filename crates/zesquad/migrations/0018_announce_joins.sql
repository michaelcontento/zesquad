-- A character added to a squad with a Discord channel is announced after its first Armory fetch,
-- so the post can show who joined (avatar, level, class). 1 while that post is still to go.
ALTER TABLE characters ADD COLUMN announce_join INTEGER NOT NULL DEFAULT 0;
