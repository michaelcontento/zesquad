# Time of day on an item's page

An item's page has a **Time of day** panel under its candles. It answers one question: *is
this item cheaper or dearer at some hours than others, and when do people actually trade it?*
For example: is a player in North America on an EU house losing out by trading in their late
evening, which is the small hours of the morning in Europe?

The code is `zesquad_core::time_of_day` (the maths and the SVG layout), `db::item_hours` (the
rows) and `web::hours_chart` (the tooltips). This page explains the choices behind them.

## What's on it

1. **Band chart.** 24 slots, midnight to 23:00, on the clock picked under *Hours in*.
   - The solid line is the lowest listing's median deviation for that hour, across the days.
     The shaded band is the middle half of those deviations (25th to 75th percentile).
   - The dashed line is the same median for the median listing price, without a band.
   - Under them, bars are this item's estimated units sold an hour. A faint line is the whole
     house's, on its own scale, to show when people trade at all.
   - Hovering an hour shows its figures: both spreads, how many days are behind them, the units
     on sale, and both sales rates.
2. **Heatmap.** A row a day and a column an hour, coloured by how far that hour's lowest listing
   was from the 24 hours around it: blue cheaper, orange dearer. Colour is full at the scale in
   the caption (a round percentage at or above nine cells in ten). Hovering a cell shows the
   price and the deviation.

They answer different questions. The band chart says what a typical day looks like and how sure
we can be. The heatmap says whether that pattern holds every day or comes from one odd day: a
pattern that holds shows as a column, one odd day as a row. With only a week of data both
matter, and the average alone would hide the second.

## How a deviation is measured

For each snapshot of the item, the reference is the **median of the item's snapshots within 12
hours either side of it** (a centred 24-hour window). The deviation is
`price / reference − 1`, in percent. This is done separately for the lowest listing and the
median listing price.

Why not measure from midnight, as first sketched?

- **One bad reading would shift a whole day.** If every hour is measured against 00:00, one
  odd midnight snapshot moves all 23 others with it.
- **A trend would show up as a pattern.** If an item falls 15% over the week, every day's later
  hours come out below its midnight. That looks like "evenings are cheap" when it is only the
  week's slide. A centred window moves with the price, so a steady trend nets out. A test
  checks this: a price falling a copper an hour reads within 0.2% at every hour.
- **A median shrugs off outliers.** A whole-day mean would be dragged by a single silly listing;
  the median of the window isn't.

A snapshot is measured only when its window is fair:

- it holds at least 12 snapshots (`MIN_WINDOW`), so one or two readings can't be the
  reference;
- it reaches at least 9 hours both ways (`MIN_REACH`). The newest snapshots only have hours
  behind them; measured against those, any trend would bias them. So the last and first nine
  hours of what's kept are left blank. Those are the blank cells at the start and end of the
  heatmap.

For each hour of the day, the deviations across the days are summarised as their median and
middle half. An hour needs at least **3 days** (`MIN_DAYS`) before it gets a spread; fewer say
nothing about how much it varies.

The heatmap cell for an hour is the median of that hour's snapshots that day. Usually there is
only one, as Battle.net makes about one dump an hour.

## Why the lowest listing leads

Both prices are shown, but the line with the band, and the heatmap, use the **lowest listing**:

- It is what a buyer pays.
- It reacts. Auctions last 12 to 48 hours, so the median of what is on sale is an average over
  a day or two of postings. It moves slowly and smooths most within-day movement away. The
  lowest listing moves as soon as someone undercuts, relists or buys the cheapest stack.

The median is still drawn (dashed) as the typical asking price. When the two disagree, it is
usually the lowest listing moving and the rest of what's on sale staying put.

## Sales by hour

Battle.net doesn't say what sold. `zesquad_core::sales` estimates it by comparing each dump with
the one before (see *Sales* in `design.md`). Each compared snapshot covers
`auction_snapshot_times.compared` seconds before it, normally about an hour. Its sales count in
the hour of **that stretch's middle**, not of the snapshot, so sales found at 05:10 over the hour
before count at 04:00.

Rates are units divided by time compared, per hour, so an hour that was compared on four days
isn't read against one compared on six. Hours never compared have no bar, which is different
from a bar of 0.

The house line is the same sum over every item, from `auction_sales` (a key range per
snapshot, about 30 ms for a week in a big house). It is there because one item's sales are thin.
Many items sell a handful a day, while the whole house shows plainly when people are trading.
Usually the house line answers "is there trade volume at this hour?" and the item's bars only
say whether this item follows it.

The estimates' caveats carry over. Cancelled auctions look like sales, so items people undercut
and relist often read high. Auctions listed and bought within the hour are never seen, so quick
sellers read low.

## Which clock

Snapshots are stored in UTC. The hours are read on a picked clock (`?tz=`):

- **Realm time by default.** EU realms keep Central European time (CET, CEST in summer). US
  realms span the continent and the houses here are region-wide, so Eastern stands in for the
  US.
- **CET, UTC and the four main US zones** to pick from. A player in Canada can read the chart
  on their own clock instead of converting.
- Daylight saving follows each zone's rules: in the EU from 01:00 UTC on the last Sunday of
  March to the last Sunday of October; in the US from 02:00 local time on the second Sunday of
  March to the first Sunday of November. It is computed rather than loaded from a time zone
  database, so the crate adds no dependency. The six zones are all the page offers.
- A day crossing a change of clock has 23 or 25 hours. Each snapshot simply lands in the
  local hour it was taken in.
- The picked clock stays in the page's links (region, house and resolution) unless it is the
  house's realm time. The links' URLs stay as they were for everyone who doesn't pick one.

## What this can and can't show

- **A week, not ten days.** Hourly snapshots are kept for seven whole days. After that, a day
  is condensed into one row (`auction_daily`) and its hours are gone. So each hour has at most
  seven samples, and in practice about six after the edges. Ten days or more would need one of:
  - keeping snapshots longer: about 9 million rows and 400 MB a week across the followed houses;
  - or condensing each finished day's hours into a small per-item, per-hour summary, such as
    each hour's deviation, sales and seconds compared. That would be about 24 times
    `auction_daily`'s rows and would let the profile cover months.

  The band chart and heatmap work unchanged with either. Whether it's worth doing depends on
  whether a week shows anything.
- **Thin items stay noisy.** With six samples an hour and a market that trades a few units a
  day, the band will be wide. That is the honest answer, and it is why the band is there. Read
  the house line for volume, and treat a single item's dip as real only when the band clears 0%
  and the heatmap shows a column.
- **Listing time isn't selling time.** An auction posted at 03:00 is still up at 20:00. For
  sellers, the question is less "when do I post" and more "will I be undercut before the buyers
  log on", so the auction's duration and the house's busy hours matter more than the posting
  hour. For buyers, the lowest listing at the hour they look is exactly what they pay, so the
  band chart answers them directly.
- **Nothing here is a trade signal.** It describes the last week. Patches, holidays and one
  big seller can all change next week.
