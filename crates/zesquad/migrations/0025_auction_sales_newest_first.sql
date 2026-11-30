-- Commodities at one price sell newest first, so an older auction gone while a newer one at
-- its price stayed up untouched was cancelled, not bought. The sales estimated since 0024
-- counted those, and the first comparison after it read the dump stored before 0024, which
-- doesn't mark commodities, so it counted every cancel. They're a few hours: dropped, and the
-- next snapshots compare with the rule (zesquad_core::sales::compare).

DELETE FROM auction_sales;
UPDATE auction_snapshot_times SET compared = NULL, sold = NULL;
