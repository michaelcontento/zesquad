-- Sales estimated before this counted cancelled commodity auctions as sold (people undercut
-- cancel and relist all day), several times the real sales for busy items. The snapshots they
-- came from are no longer read as compared, and their sales are dropped: the next snapshots
-- compare with the new rule (zesquad_core::sales::compare). Days already condensed keep their
-- old figures. The raw dumps (the archive) can rebuild them.

DELETE FROM auction_sales;
UPDATE auction_snapshot_times SET compared = NULL, sold = NULL;

-- The dearest unit sold since the snapshot before, per item: for a commodity, how far up its
-- listings buying reached in that time.
ALTER TABLE auction_sales ADD COLUMN high INTEGER;
