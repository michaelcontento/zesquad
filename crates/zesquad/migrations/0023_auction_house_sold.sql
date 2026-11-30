-- Units the whole house sold since the snapshot before, beside how long that was (compared),
-- so an item's hours of the day can draw the house's trade without summing every item's sales
-- on each page view. NULL where nothing was compared.

ALTER TABLE auction_snapshot_times ADD COLUMN sold INTEGER;

-- Filled from the sales still kept (about a week), in one pass over them.
UPDATE auction_snapshot_times SET sold = kept.sold
FROM (
    SELECT region, house, at, SUM(sold) AS sold
    FROM auction_sales
    GROUP BY region, house, at
) AS kept
WHERE auction_snapshot_times.region = kept.region
  AND auction_snapshot_times.house = kept.house
  AND auction_snapshot_times.at = kept.at;

UPDATE auction_snapshot_times SET sold = 0 WHERE compared IS NOT NULL AND sold IS NULL;
