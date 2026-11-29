-- The lowest of a day's snapshot medians, beside the highest (max_price), so a day's candle
-- has wicks both ways once its snapshots are gone. NULL for days condensed before this whose
-- snapshots were already pruned; min_price is the lowest listing, not the lowest median.

ALTER TABLE auction_daily ADD COLUMN low_price INTEGER;

-- Filled from the snapshots still kept (about a week), in one pass over them.
UPDATE auction_daily SET low_price = kept.low
FROM (
    SELECT region, house, at / 86400 AS day, item, MIN(median_price) AS low
    FROM auction_snapshots
    GROUP BY region, house, day, item
) AS kept
WHERE auction_daily.region = kept.region
  AND auction_daily.house = kept.house
  AND auction_daily.day = kept.day
  AND auction_daily.item = kept.item;
