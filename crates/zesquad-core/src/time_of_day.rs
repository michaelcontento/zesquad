//! An item's price and sales by hour of the day, to see whether some hours are cheaper or
//! dearer than others and when people trade. Built from the hourly snapshots (about a week of
//! them), laid out as SVG on the server like [`crate::candles`]: a band chart (each hour's
//! spread across the days, units sold under it) and a heatmap (a row a day, a cell an hour).
//!
//! Each snapshot is measured against the median of the 24 hours around it, not against
//! midnight or a whole-week average, so a price drifting over the week doesn't read as a
//! pattern within the day. See `docs/time-of-day.md` for why.

use crate::archive::Utc;
use crate::auctions::{self, DAY};
use crate::candles::Tick;
use crate::region::Region;

const HOUR: i64 = 3_600;

/// Half the window a snapshot is measured against.
pub const HALF_WINDOW: i64 = 12 * HOUR;
/// How far the window must reach on each side: a snapshot near either end of what's kept would
/// be measured against only the hours before (or after) it, which a trend skews.
pub const MIN_REACH: i64 = 9 * HOUR;
/// Readings the window needs, so one odd snapshot can't be the reference.
pub const MIN_WINDOW: usize = 12;
/// Days an hour needs before its spread is shown: fewer than three say nothing about a spread.
pub const MIN_DAYS: usize = 3;

/// The clock the hours are read on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Utc,
    /// Central European (CET, CEST in summer): EU realm time.
    Cet,
    /// The four main US zones, with US daylight saving.
    Eastern,
    Central,
    Mountain,
    Pacific,
}

impl Zone {
    pub const ALL: [Self; 6] = [
        Self::Cet,
        Self::Utc,
        Self::Eastern,
        Self::Central,
        Self::Mountain,
        Self::Pacific,
    ];

    /// The region's realm time: CET in Europe. US realms span the continent; Eastern stands
    /// for them. No Taiwan house is followed and none of the zones is Taiwan's, so UTC rather
    /// than a wrong clock.
    #[must_use]
    pub fn realm(region: Region) -> Self {
        match region {
            Region::Eu => Self::Cet,
            Region::Us => Self::Eastern,
            Region::Tw => Self::Utc,
        }
    }

    /// From the page's `?tz=`; the region's realm time when missing or unknown.
    #[must_use]
    pub fn parse(s: Option<&str>, region: Region) -> Self {
        Self::ALL
            .into_iter()
            .find(|z| Some(z.slug()) == s)
            .unwrap_or(Self::realm(region))
    }

    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            Self::Utc => "utc",
            Self::Cet => "cet",
            Self::Eastern => "et",
            Self::Central => "ct",
            Self::Mountain => "mt",
            Self::Pacific => "pt",
        }
    }

    /// The abbreviation in use at `at`, daylight saving included: CEST in a European summer,
    /// EDT in an American one. For times read on this clock, so they can be converted.
    #[must_use]
    pub fn abbrev(self, at: i64) -> &'static str {
        let summer = self.offset(at) > self.standard();
        match (self, summer) {
            (Self::Utc, _) => "UTC",
            (Self::Cet, false) => "CET",
            (Self::Cet, true) => "CEST",
            (Self::Eastern, false) => "EST",
            (Self::Eastern, true) => "EDT",
            (Self::Central, false) => "CST",
            (Self::Central, true) => "CDT",
            (Self::Mountain, false) => "MST",
            (Self::Mountain, true) => "MDT",
            (Self::Pacific, false) => "PST",
            (Self::Pacific, true) => "PDT",
        }
    }

    /// Short and the same all year, for the picker.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Utc => "UTC",
            Self::Cet => "CET",
            Self::Eastern => "ET",
            Self::Central => "CT",
            Self::Mountain => "MT",
            Self::Pacific => "PT",
        }
    }

    /// In full, for sentences.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Utc => "UTC",
            Self::Cet => "Central European time",
            Self::Eastern => "US Eastern time",
            Self::Central => "US Central time",
            Self::Mountain => "US Mountain time",
            Self::Pacific => "US Pacific time",
        }
    }

    /// Seconds to add to `at` (Unix seconds) for the local time, daylight saving included:
    /// the EU's from 01:00 UTC on the last Sunday of March to the last Sunday of October, the
    /// US's from 02:00 local on the second Sunday of March to the first Sunday of November.
    #[must_use]
    pub fn offset(self, at: i64) -> i64 {
        let year = Utc::from_unix(at).year;
        let standard = self.standard();
        let (start, end) = match self {
            Self::Utc => return 0,
            Self::Cet => (
                last_sunday(year, 3) * DAY + HOUR,
                last_sunday(year, 10) * DAY + HOUR,
            ),
            Self::Eastern | Self::Central | Self::Mountain | Self::Pacific => (
                nth_sunday(year, 3, 2) * DAY + 2 * HOUR - standard,
                nth_sunday(year, 11, 1) * DAY + 2 * HOUR - (standard + HOUR),
            ),
        };
        if (start..end).contains(&at) {
            standard + HOUR
        } else {
            standard
        }
    }

    /// The offset outside daylight saving.
    fn standard(self) -> i64 {
        match self {
            Self::Utc => 0,
            Self::Cet => HOUR,
            Self::Eastern => -5 * HOUR,
            Self::Central => -6 * HOUR,
            Self::Mountain => -7 * HOUR,
            Self::Pacific => -8 * HOUR,
        }
    }

    /// The local day (days since the epoch, as if the local clock were UTC) and hour of `at`.
    #[must_use]
    pub fn day_hour(self, at: i64) -> (i64, u32) {
        let local = at + self.offset(at);
        let hour = u32::try_from(local.rem_euclid(DAY) / HOUR).unwrap_or_default();
        (local.div_euclid(DAY), hour)
    }
}

/// Days since the epoch of a calendar date (Howard Hinnant's `days_from_civil`).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// 0 for Sunday: the epoch was a Thursday.
fn weekday(day: i64) -> i64 {
    (day + 4).rem_euclid(7)
}

fn last_sunday(year: i64, month: i64) -> i64 {
    let last = if month == 12 {
        days_from_civil(year + 1, 1, 1) - 1
    } else {
        days_from_civil(year, month + 1, 1) - 1
    };
    last - weekday(last)
}

fn nth_sunday(year: i64, month: i64, n: i64) -> i64 {
    let first = days_from_civil(year, month, 1);
    first + (7 - weekday(first)) % 7 + 7 * (n - 1)
}

/// An item in one snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub at: i64,
    /// The cheapest listing: what a buyer pays.
    pub lowest: u64,
    /// The median by units: the typical asking price.
    pub median: u64,
    /// Units on sale.
    pub quantity: u64,
}

/// A snapshot compared with the one before it (see [`crate::sales`]): how long between them,
/// and the item's and the whole house's units sold in that time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Compared {
    pub at: i64,
    pub seconds: i64,
    pub sold: u64,
    pub house_sold: u64,
}

/// How far from the 24 hours around them an hour's snapshots were, across the days, in
/// percent: the middle half (`low` to `high`) and the median.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spread {
    pub low: f64,
    pub mid: f64,
    pub high: f64,
    /// Days behind it.
    pub n: usize,
}

/// One hour of the day, across the days kept.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hour {
    pub hour: u32,
    /// The lowest listing's and the median's spread; `None` with fewer than [`MIN_DAYS`].
    pub lowest: Option<Spread>,
    pub median: Option<Spread>,
    /// The median of units on sale in this hour's snapshots.
    pub on_sale: Option<u64>,
    /// Units sold an hour, the item's and the whole house's; `None` when nothing in this hour
    /// was compared.
    pub sold: Option<f64>,
    pub house_sold: Option<f64>,
}

/// One hour of one day: how far the lowest listing was from the 24 hours around it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    /// The local day (see [`Zone::day_hour`]).
    pub day: i64,
    pub hour: u32,
    pub pct: f64,
    /// The lowest listing, the median of the hour's snapshots when there were more than one.
    pub lowest: u64,
}

/// An item's hours of the day.
#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    /// Midnight to 23:00.
    pub hours: Vec<Hour>,
    /// The local days with any cell, oldest first: the heatmap's rows.
    pub days: Vec<i64>,
    pub cells: Vec<Cell>,
}

/// `points` (one item's snapshots) and `compared` read on `zone`'s clock, from `since` on.
/// Each snapshot's lowest listing and median are measured against the median of the
/// snapshots within [`HALF_WINDOW`] of it (earlier ones included, so the first hours after
/// `since` can be measured), when those reach [`MIN_REACH`] both ways and number
/// [`MIN_WINDOW`]. An hour of a day counts once however many snapshots it had. Each compared
/// stretch's sales are shared among the clock hours it covers, by how much of it falls in
/// each. `None` when no snapshot could be measured and nothing was compared.
#[must_use]
#[allow(clippy::cast_precision_loss)] // units and seconds, far below 2^52
pub fn profile(points: &[Point], compared: &[Compared], zone: Zone, since: i64) -> Option<Profile> {
    let mut points = points.to_vec();
    points.sort_by_key(|p| p.at);
    let mut on_sale: Vec<Vec<u64>> = vec![Vec::new(); 24];
    // Each measured snapshot: its local day and hour, how far its lowest listing and median
    // were from the hours around it, and its lowest listing.
    let mut measured: Vec<((i64, u32), f64, f64, u64)> = Vec::new();
    for (i, p) in points.iter().enumerate().filter(|(_, p)| p.at >= since) {
        let (day, hour) = zone.day_hour(p.at);
        on_sale[hour as usize].push(p.quantity);
        let Some((lowest, median)) = reference(&points, i) else {
            continue;
        };
        let pct = |v: u64, r: f64| (v as f64 / r - 1.0) * 100.0;
        measured.push((
            (day, hour),
            pct(p.lowest, lowest),
            pct(p.median, median),
            p.lowest,
        ));
    }

    // Units sold and seconds compared in each clock hour. Every zone here is a whole number
    // of hours from UTC, so its hours start where UTC's do.
    let mut sold = [(0.0f64, 0.0f64, 0i64); 24];
    for c in compared.iter().filter(|c| c.seconds > 0 && c.at >= since) {
        let (from, to) = (c.at - c.seconds, c.at);
        let mut t = from;
        while t < to {
            let next = ((t.div_euclid(HOUR) + 1) * HOUR).min(to);
            let share = (next - t) as f64 / c.seconds as f64;
            let s = &mut sold[zone.day_hour(t).1 as usize];
            s.0 += c.sold as f64 * share;
            s.1 += c.house_sold as f64 * share;
            s.2 += next - t;
            t = next;
        }
    }

    // A cell per hour of each day, the median of its snapshots; the hour's spread is over
    // the cells, a value a day.
    measured.sort_by_key(|m| m.0);
    let mut by_hour: Vec<(Vec<f64>, Vec<f64>)> = vec![Default::default(); 24];
    let mut cells: Vec<Cell> = Vec::new();
    for group in measured.chunk_by(|a, b| a.0 == b.0) {
        let (day, hour) = group[0].0;
        let mut lo: Vec<f64> = group.iter().map(|m| m.1).collect();
        let mut med: Vec<f64> = group.iter().map(|m| m.2).collect();
        let mut lowest: Vec<u64> = group.iter().map(|m| m.3).collect();
        lowest.sort_unstable();
        let pct = quantile(&mut lo, 0.5);
        by_hour[hour as usize].0.push(pct);
        by_hour[hour as usize].1.push(quantile(&mut med, 0.5));
        cells.push(Cell {
            day,
            hour,
            pct,
            lowest: lowest[(lowest.len() - 1) / 2],
        });
    }
    if cells.is_empty() && sold.iter().all(|s| s.2 == 0) {
        return None;
    }
    let mut days: Vec<i64> = cells.iter().map(|c| c.day).collect();
    days.dedup();

    let hours = by_hour
        .into_iter()
        .zip(on_sale)
        .zip(sold)
        .zip(0..)
        .map(|((((mut lo, mut med), mut qty), (s, hs, secs)), hour)| {
            let rate = |units: f64| (secs > 0).then(|| units * HOUR as f64 / secs as f64);
            qty.sort_unstable();
            Hour {
                hour,
                lowest: spread(&mut lo),
                median: spread(&mut med),
                on_sale: qty.get(qty.len().saturating_sub(1) / 2).copied(),
                sold: rate(s),
                house_sold: rate(hs),
            }
        })
        .collect();
    Some(Profile { hours, days, cells })
}

/// The median lowest listing and median of the snapshots around `points[i]`, when there are
/// enough of them reaching far enough both ways.
#[allow(clippy::cast_precision_loss)] // copper, far below 2^52
fn reference(points: &[Point], i: usize) -> Option<(f64, f64)> {
    let at = points[i].at;
    let from = points.partition_point(|p| p.at < at - HALF_WINDOW);
    let to = points.partition_point(|p| p.at <= at + HALF_WINDOW);
    let window = &points[from..to];
    if window.len() < MIN_WINDOW
        || window[0].at > at - MIN_REACH
        || window[window.len() - 1].at < at + MIN_REACH
    {
        return None;
    }
    let mut lowest: Vec<f64> = window.iter().map(|p| p.lowest as f64).collect();
    let mut median: Vec<f64> = window.iter().map(|p| p.median as f64).collect();
    let (lowest, median) = (quantile(&mut lowest, 0.5), quantile(&mut median, 0.5));
    (lowest > 0.0 && median > 0.0).then_some((lowest, median))
}

fn spread(values: &mut [f64]) -> Option<Spread> {
    (values.len() >= MIN_DAYS).then(|| Spread {
        low: quantile(values, 0.25),
        mid: quantile(values, 0.5),
        high: quantile(values, 0.75),
        n: values.len(),
    })
}

/// The `q` quantile of `values`, interpolating between the two nearest. Sorts them.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)] // an index, from a fraction of a length far below 2^52
fn quantile(values: &mut [f64], q: f64) -> f64 {
    values.sort_by(f64::total_cmp);
    let pos = q * (values.len() - 1) as f64;
    let (i, frac) = (pos.floor() as usize, pos.fract());
    let next = values.get(i + 1).copied().unwrap_or(values[i]);
    values[i] + (next - values[i]) * frac
}

/// The band chart's size, in pixels: the price pane over the sales pane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    pub plot_w: f64,
    pub price_h: f64,
    pub gap: f64,
    pub sold_h: f64,
}

impl Size {
    #[must_use]
    pub fn sold_top(self) -> f64 {
        self.price_h + self.gap
    }

    #[must_use]
    pub fn bottom(self) -> f64 {
        self.sold_top() + self.sold_h
    }
}

/// An hour's slot in the band chart, and its bar of units sold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slot {
    pub x: f64,
    pub w: f64,
    pub bar_x: f64,
    pub bar_w: f64,
    pub bar_y: f64,
    pub bar_h: f64,
}

/// The band chart laid out: SVG paths and where its labels go.
#[derive(Debug, Clone, PartialEq)]
pub struct BandChart {
    /// The lowest listing's middle half, and its median, a line.
    pub band: String,
    pub line: String,
    /// The median's median, a line.
    pub median: String,
    /// Percent levels, top to bottom; one of them is 0.
    pub levels: Vec<Tick>,
    pub zero: f64,
    /// The hours along the bottom, every third.
    pub hours: Vec<Tick>,
    pub slots: Vec<Slot>,
    /// The whole house's sales an hour, a line on its own scale over the item's bars.
    pub house: String,
    /// The pane's top for the item's bars and the house's line, units an hour.
    pub most_sold: f64,
    pub most_house: f64,
}

/// Lays `profile` out: hours left to right, percent up, units sold under it. `None` when no
/// hour has a spread and nothing sold.
#[must_use]
#[allow(clippy::cast_precision_loss)] // pixels
pub fn band_chart(profile: &Profile, size: Size) -> Option<BandChart> {
    let spreads = || {
        profile
            .hours
            .iter()
            .flat_map(|h| [h.lowest, h.median])
            .flatten()
    };
    let most_sold = profile
        .hours
        .iter()
        .filter_map(|h| h.sold)
        .fold(0.0, f64::max);
    let most_house = profile
        .hours
        .iter()
        .filter_map(|h| h.house_sold)
        .fold(0.0, f64::max);
    if spreads().next().is_none() && most_sold == 0.0 && most_house == 0.0 {
        return None;
    }
    let lo = spreads().map(|s| s.low.min(s.mid)).fold(0.0, f64::min);
    let hi = spreads().map(|s| s.high.max(s.mid)).fold(0.0, f64::max);
    let step = nice_pct((hi - lo) / 4.0);
    let (mut bottom, mut top) = ((lo / step).floor() * step, (hi / step).ceil() * step);
    if top - bottom < step / 2.0 {
        (bottom, top) = (bottom - step, top + step);
    }
    let y = |pct: f64| round((top - pct) / (top - bottom) * size.price_h);
    let slot = size.plot_w / 24.0;
    let x = |hour: u32| round((f64::from(hour) + 0.5) * slot);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a handful of steps
    let steps = ((top - bottom) / step).round() as u32;
    let levels = (0..=steps)
        .map(|n| top - f64::from(n) * step)
        .map(|p| Tick {
            pos: y(p),
            label: percent(p),
        })
        .collect();
    let bar_w = round(slot * 0.6);
    let pane = |v: Option<f64>, most: f64| {
        v.filter(|_| most > 0.0)
            .map_or(0.0, |v| round(v / most * size.sold_h))
    };
    let slots = profile
        .hours
        .iter()
        .map(|h| {
            let bar_h = pane(h.sold, most_sold);
            Slot {
                x: round(f64::from(h.hour) * slot),
                w: round(slot),
                bar_x: round(x(h.hour) - bar_w / 2.0),
                bar_w,
                bar_y: round(size.bottom() - bar_h),
                bar_h,
            }
        })
        .collect();
    let line_of = |f: &dyn Fn(&Hour) -> Option<(f64, f64)>| path(profile.hours.iter().map(f));
    let band = band_path(profile, &x, &y, slot);
    let line = line_of(&|h| h.lowest.map(|s| (x(h.hour), y(s.mid))));
    let median = line_of(&|h| h.median.map(|s| (x(h.hour), y(s.mid))));
    let house = line_of(&|h| {
        h.house_sold
            .map(|v| (x(h.hour), round(size.bottom() - pane(Some(v), most_house))))
    });
    let hours = (0..24)
        .step_by(3)
        .map(|h| Tick {
            pos: x(h),
            label: format!("{h:02}"),
        })
        .collect();
    Some(BandChart {
        band,
        line,
        median,
        levels,
        zero: y(0.0),
        hours,
        slots,
        house,
        most_sold,
        most_house,
    })
}

/// The lowest listing's middle half as one closed SVG shape per run of hours with a spread;
/// a lone hour is a quarter-slot either side, so it still shows.
fn band_path(
    profile: &Profile,
    x: &dyn Fn(u32) -> f64,
    y: &dyn Fn(f64) -> f64,
    slot: f64,
) -> String {
    runs(profile.hours.iter().map(|h| h.lowest.map(|s| (h.hour, s))))
        .into_iter()
        .map(|run| {
            let pad = if run.len() == 1 { slot / 4.0 } else { 0.0 };
            let (first, last) = (run[0].0, run[run.len() - 1].0);
            let mut top_edge: Vec<(f64, f64)> =
                run.iter().map(|(h, s)| (x(*h), y(s.high))).collect();
            let mut bottom_edge: Vec<(f64, f64)> =
                run.iter().rev().map(|(h, s)| (x(*h), y(s.low))).collect();
            if pad > 0.0 {
                top_edge = vec![
                    (x(first) - pad, top_edge[0].1),
                    (x(last) + pad, top_edge[0].1),
                ];
                bottom_edge = vec![
                    (x(last) + pad, bottom_edge[0].1),
                    (x(first) - pad, bottom_edge[0].1),
                ];
            }
            let pts: Vec<String> = top_edge
                .iter()
                .chain(&bottom_edge)
                .map(|(px, py)| format!("{},{}", round(*px), py))
                .collect();
            format!("M{} Z", pts.join(" L"))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Consecutive `Some`s, each run apart.
fn runs<T>(items: impl Iterator<Item = Option<T>>) -> Vec<Vec<T>> {
    let mut out: Vec<Vec<T>> = vec![Vec::new()];
    for item in items {
        match item {
            Some(v) => out.last_mut().map_or_default(|r| r.push(v)),
            None if out.last().is_some_and(|r| !r.is_empty()) => out.push(Vec::new()),
            None => {}
        }
    }
    out.retain(|r| !r.is_empty());
    out
}

/// An SVG path through the points, broken where one is missing; a lone point is a dot-sized
/// stroke so it still shows.
fn path(points: impl Iterator<Item = Option<(f64, f64)>>) -> String {
    runs(points)
        .iter()
        .map(|run| {
            let pts: Vec<String> = run.iter().map(|(x, y)| format!("{x},{y}")).collect();
            if run.len() == 1 {
                format!("M{} h0.1", pts[0])
            } else {
                format!("M{}", pts.join(" L"))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A heatmap cell laid out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeatCell {
    pub x: f64,
    pub y: f64,
    /// `cheap` or `dear`.
    pub class: &'static str,
    /// How strongly coloured, 0 to 1: the share of the scale.
    pub strength: f64,
    pub cell: Cell,
}

/// The heatmap laid out: a row a day, a column an hour.
#[derive(Debug, Clone, PartialEq)]
pub struct Heatmap {
    pub cell_w: f64,
    pub cell_h: f64,
    pub width: f64,
    pub height: f64,
    /// Each row's middle and its day.
    pub rows: Vec<Tick>,
    pub hours: Vec<Tick>,
    pub cells: Vec<HeatCell>,
    /// Percent at which a cell is fully coloured: round, and at least nine in ten cells'.
    pub scale: f64,
}

/// Lays out `profile`'s cells, `cell_h` high, across `plot_w`. `None` without cells.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)] // pixels and an index into the cells
pub fn heatmap(profile: &Profile, plot_w: f64, cell_h: f64) -> Option<Heatmap> {
    if profile.cells.is_empty() {
        return None;
    }
    let mut size: Vec<f64> = profile.cells.iter().map(|c| c.pct.abs()).collect();
    size.sort_by(f64::total_cmp);
    let p90 = size[((size.len() - 1) as f64 * 0.9).round() as usize];
    let scale = nice_pct(p90);
    let cell_w = round(plot_w / 24.0);
    let row = |day: i64| profile.days.iter().position(|d| *d == day).unwrap_or(0) as f64;
    let cells = profile
        .cells
        .iter()
        .map(|&c| HeatCell {
            x: round(f64::from(c.hour) * plot_w / 24.0),
            y: round(row(c.day) * cell_h),
            class: if c.pct < 0.0 { "cheap" } else { "dear" },
            strength: ((c.pct.abs() / scale).min(1.0) * 100.0).round() / 100.0,
            cell: c,
        })
        .collect();
    let rows = profile
        .days
        .iter()
        .enumerate()
        .map(|(i, d)| Tick {
            pos: round((i as f64 + 0.5) * cell_h),
            label: auctions::day_label(*d),
        })
        .collect();
    let hours = (0..24)
        .step_by(3)
        .map(|h| Tick {
            pos: round((f64::from(h) + 0.5) * plot_w / 24.0),
            label: format!("{h:02}"),
        })
        .collect();
    Some(Heatmap {
        cell_w,
        cell_h,
        width: plot_w,
        height: round(profile.days.len() as f64 * cell_h),
        rows,
        hours,
        cells,
        scale,
    })
}

/// The smallest of 1, 2 or 5 times a power of ten, in percent, that is at least `n`, and
/// never below 1%: the steps and scales stay readable.
fn nice_pct(n: f64) -> f64 {
    let mut magnitude = 1.0;
    loop {
        for m in [1.0, 2.0, 5.0] {
            if m * magnitude >= n {
                return m * magnitude;
            }
        }
        magnitude *= 10.0;
    }
}

/// `+5%`, `0%`, `−12%` (a real minus sign), to a whole percent; `±0.4%` and finer to a tenth.
#[must_use]
pub fn percent(p: f64) -> String {
    let p = if p.abs() < 0.05 { 0.0 } else { p };
    let digits = usize::from(p.abs() > 0.0 && p.abs() < 1.0);
    let body = format!("{:.digits$}", p.abs());
    match p.partial_cmp(&0.0) {
        Some(std::cmp::Ordering::Greater) => format!("+{body}%"),
        Some(std::cmp::Ordering::Less) => format!("−{body}%"),
        _ => "0%".to_owned(),
    }
}

/// To a tenth of a pixel, which keeps the markup short.
fn round(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// Mon 23 Nov 2026 00:00 UTC.
    const MONDAY: i64 = 1_795_392_000;

    fn point(at: i64, lowest: u64) -> Point {
        Point {
            at,
            lowest,
            median: lowest * 2,
            quantity: 10,
        }
    }

    #[test]
    fn zones_follow_daylight_saving() {
        let at = |y, m, d, h| days_from_civil(y, m, d) * DAY + h * HOUR;
        assert_eq!(MONDAY, at(2026, 11, 23, 0));
        assert_eq!(weekday(days_from_civil(2026, 11, 29)), 0);
        // EU 2026: 29 March to 25 October, at 01:00 UTC.
        assert_eq!(last_sunday(2026, 3), days_from_civil(2026, 3, 29));
        assert_eq!(last_sunday(2026, 10), days_from_civil(2026, 10, 25));
        assert_eq!(Zone::Cet.offset(at(2026, 3, 29, 0) + 3_599), HOUR);
        assert_eq!(Zone::Cet.offset(at(2026, 3, 29, 1)), 2 * HOUR);
        assert_eq!(Zone::Cet.offset(at(2026, 10, 25, 0) + 3_599), 2 * HOUR);
        assert_eq!(Zone::Cet.offset(at(2026, 10, 25, 1)), HOUR);
        // US 2026: 8 March 07:00 UTC (2am EST) to 1 November 06:00 UTC (2am EDT).
        assert_eq!(nth_sunday(2026, 3, 2), days_from_civil(2026, 3, 8));
        assert_eq!(nth_sunday(2026, 11, 1), days_from_civil(2026, 11, 1));
        assert_eq!(Zone::Eastern.offset(at(2026, 3, 8, 7) - 1), -5 * HOUR);
        assert_eq!(Zone::Eastern.offset(at(2026, 3, 8, 7)), -4 * HOUR);
        assert_eq!(Zone::Eastern.offset(at(2026, 11, 1, 6) - 1), -4 * HOUR);
        assert_eq!(Zone::Eastern.offset(at(2026, 11, 1, 6)), -5 * HOUR);
        assert_eq!(Zone::Pacific.offset(at(2026, 7, 1, 0)), -7 * HOUR);
        assert_eq!(Zone::Utc.offset(at(2026, 7, 1, 0)), 0);
        // 03:00 UTC on Monday is 04:00 CET Monday and 22:00 Sunday in Eastern.
        let day = MONDAY / DAY;
        assert_eq!(Zone::Cet.day_hour(MONDAY + 3 * HOUR), (day, 4));
        assert_eq!(Zone::Eastern.day_hour(MONDAY + 3 * HOUR), (day - 1, 22));
    }

    #[test]
    fn zones_name_their_season() {
        let at = |y, m, d| days_from_civil(y, m, d) * DAY + 12 * HOUR;
        let winter = at(2026, 1, 15);
        let summer = at(2026, 7, 15);
        // Early April: summer on both sides, though half a year before was too.
        let april = at(2026, 4, 5);
        assert_eq!(Zone::Cet.abbrev(winter), "CET");
        assert_eq!(Zone::Cet.abbrev(summer), "CEST");
        assert_eq!(Zone::Cet.abbrev(april), "CEST");
        assert_eq!(Zone::Eastern.abbrev(winter), "EST");
        assert_eq!(Zone::Pacific.abbrev(april), "PDT");
        assert_eq!(Zone::Utc.abbrev(summer), "UTC");
    }

    #[test]
    fn zones_parse_and_default_to_realm_time() {
        assert_eq!(Zone::parse(None, Region::Eu), Zone::Cet);
        assert_eq!(Zone::realm(Region::Tw), Zone::Utc);
        assert_eq!(Zone::parse(Some("x"), Region::Us), Zone::Eastern);
        for z in Zone::ALL {
            assert_eq!(Zone::parse(Some(z.slug()), Region::Eu), z);
        }
    }

    #[test]
    fn quantiles_interpolate() {
        let mut v = [4.0, 1.0, 3.0, 2.0];
        assert!((quantile(&mut v, 0.5) - 2.5).abs() < 1e-9);
        assert!((quantile(&mut v, 0.25) - 1.75).abs() < 1e-9);
        assert!((quantile(&mut [7.0], 0.75) - 7.0).abs() < 1e-9);
    }

    #[test]
    fn percents_read_like_people_write_them() {
        assert_eq!(percent(5.0), "+5%");
        assert_eq!(percent(-12.4), "−12%");
        assert_eq!(percent(0.0), "0%");
        assert_eq!(percent(0.01), "0%");
        assert_eq!(percent(-0.5), "−0.5%");
    }

    /// A week of hourly snapshots at 100c, but 80c every day at 04:00 CET (03:00 UTC).
    fn cheap_at_four() -> Vec<Point> {
        (0..7 * 24)
            .map(|i| {
                let at = MONDAY + i * HOUR + 120;
                point(at, if i % 24 == 3 { 80 } else { 100 })
            })
            .collect()
    }

    #[test]
    fn a_daily_dip_shows_in_its_hour_and_not_elsewhere() {
        let p = profile(&cheap_at_four(), &[], Zone::Cet, i64::MIN).unwrap();
        let four = p.hours[4].lowest.unwrap();
        assert!((four.mid + 20.0).abs() < 1e-9, "{four:?}");
        // The ends of the week can't be measured: they lack 9 hours on one side. Monday's
        // 04:00 is too early; 10:00 is just far enough in.
        assert_eq!(four.n, 6);
        assert_eq!(p.hours[10].lowest.unwrap().n, 7);
        for h in p.hours.iter().filter(|h| h.hour != 4) {
            let s = h.lowest.unwrap();
            assert!(s.mid.abs() < 1e-9 && s.low.abs() < 1e-9, "{h:?}");
        }
        // The median, at twice the lowest, moves the same way.
        assert!((p.hours[4].median.unwrap().mid + 20.0).abs() < 1e-9);
        assert_eq!(p.hours[4].on_sale, Some(10));
        // A row a day, Monday to Sunday in CET; each 04:00 cell measured is cheap.
        assert_eq!(p.days.len(), 7);
        let fours: Vec<&Cell> = p.cells.iter().filter(|c| c.hour == 4).collect();
        assert_eq!(fours.len(), 6);
        assert!(fours.iter().all(|c| c.pct < -19.0));
        // In Eastern the same dip is at 22:00.
        let et = profile(&cheap_at_four(), &[], Zone::Eastern, i64::MIN).unwrap();
        assert!((et.hours[22].lowest.unwrap().mid + 20.0).abs() < 1e-9);

        // Two snapshots in an hour still make one day.
        let mut twice = cheap_at_four();
        twice.extend((0..7).map(|d| point(MONDAY + d * DAY + 3 * HOUR + 2_400, 80)));
        let p = profile(&twice, &[], Zone::Cet, i64::MIN).unwrap();
        assert_eq!(p.hours[4].lowest.unwrap().n, 6);
        assert_eq!(p.cells.iter().filter(|c| c.hour == 4).count(), 6);

        // From Tuesday on, Monday isn't shown but still measures Tuesday's first hours.
        let p = profile(&cheap_at_four(), &[], Zone::Cet, MONDAY + DAY).unwrap();
        assert_eq!(p.days.len(), 6);
        assert_eq!(p.hours[1].lowest.unwrap().n, 6);
        assert_eq!(p.hours[10].lowest.unwrap().n, 6);
    }

    #[test]
    fn a_trend_over_the_week_is_not_a_pattern_in_the_day() {
        // Falling a copper an hour from 1000c: against midnight, every evening would read
        // cheap. Against the 24 hours around it, each hour is about where it should be.
        let points: Vec<Point> = (0..7 * 24)
            .map(|i| point(MONDAY + i * HOUR, 1_000 - u64::try_from(i).unwrap()))
            .collect();
        let p = profile(&points, &[], Zone::Utc, i64::MIN).unwrap();
        for h in &p.hours {
            let s = h.lowest.unwrap();
            assert!(s.mid.abs() < 0.2, "{h:?}");
        }
    }

    #[test]
    fn sales_count_in_the_hours_they_cover_as_a_rate() {
        // Compared at 05:00 UTC over the hour before, and at 06:30 over the two hours before:
        // that one's sales are shared among 04:00 (half an hour), 05:00 and 06:00 (half).
        let c = |at, seconds, sold, house_sold| Compared {
            at: MONDAY + at,
            seconds,
            sold,
            house_sold,
        };
        let compared = [
            c(5 * HOUR, HOUR, 6, 600),
            c(6 * HOUR + 1_800, 2 * HOUR, 8, 800),
        ];
        let p = profile(&[], &compared, Zone::Utc, i64::MIN).unwrap();
        // 6 + 2 units over an hour and a half.
        assert!((p.hours[4].sold.unwrap() - 16.0 / 3.0).abs() < 1e-9);
        assert_eq!(p.hours[5].sold, Some(4.0));
        assert_eq!(p.hours[5].house_sold, Some(400.0));
        assert_eq!(p.hours[6].sold, Some(4.0));
        assert_eq!(p.hours[3].sold, None);
        assert!(p.cells.is_empty() && p.days.is_empty());
        // Compared before `since`: left out.
        let p = profile(&[], &compared, Zone::Utc, MONDAY + 5 * HOUR + 1).unwrap();
        assert_eq!(p.hours[4].sold, Some(4.0));
        assert_eq!(profile(&[], &[], Zone::Utc, i64::MIN), None);
    }

    #[test]
    fn the_band_chart_puts_cheap_low_and_sales_on_the_bottom() {
        let mut compared = Vec::new();
        for d in 0..7 {
            compared.push(Compared {
                at: MONDAY + d * DAY + 4 * HOUR,
                seconds: HOUR,
                sold: 3,
                house_sold: 30,
            });
        }
        let p = profile(&cheap_at_four(), &compared, Zone::Cet, i64::MIN).unwrap();
        let size = Size {
            plot_w: 240.0,
            price_h: 100.0,
            gap: 10.0,
            sold_h: 50.0,
        };
        let c = band_chart(&p, size).unwrap();
        // −20% to 0%: levels every 5%, 0% at the top.
        let labels: Vec<&str> = c.levels.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(labels, ["0%", "−5%", "−10%", "−15%", "−20%"]);
        assert_eq!(c.zero, 0.0);
        // 04:00 CET is 03:00 UTC: the sales there (03:30 UTC) land in 04:00 CET...
        assert_eq!(c.most_sold, 3.0);
        assert_eq!(c.slots[4].bar_h, 50.0);
        assert_eq!(c.slots[4].bar_y, 110.0);
        assert_eq!(c.slots[5].bar_h, 0.0);
        assert!(
            c.line.starts_with("M5,0 L15,0 L25,0 L35,0 L45,100"),
            "{}",
            c.line
        );
        assert_eq!(
            c.hours[1],
            Tick {
                pos: 35.0,
                label: "03".into()
            }
        );
        assert!(c.house.starts_with("M45,110"), "{}", c.house);
        let h = heatmap(&p, 240.0, 10.0).unwrap();
        assert_eq!(h.rows.len(), 7);
        assert_eq!(h.rows[0].label, "Mon 23 Nov");
        // Nine in ten cells are 0%: the scale is the least, 1%.
        assert!((h.scale - 1.0).abs() < 1e-9);
        let four = h.cells.iter().find(|c| c.cell.hour == 4).unwrap();
        assert_eq!((four.class, four.strength, four.x), ("cheap", 1.0, 40.0));
    }

    #[test]
    fn lone_hours_still_draw() {
        assert_eq!(
            path(
                [
                    None,
                    Some((1.0, 2.0)),
                    None,
                    Some((3.0, 4.0)),
                    Some((5.0, 6.0))
                ]
                .into_iter()
            ),
            "M1,2 h0.1 M3,4 L5,6"
        );
        assert_eq!(runs([None::<u8>, None].into_iter()), Vec::<Vec<u8>>::new());
    }

    proptest! {
        #[test]
        fn the_charts_stay_inside_their_panes(
            prices in prop::collection::vec((1u64..10_000_000, 0u64..500), 1..250),
            zone in prop::sample::select(Zone::ALL.to_vec()),
            start in 1_700_000_000i64..1_900_000_000,
        ) {
            let points: Vec<Point> = prices
                .iter()
                .enumerate()
                .map(|(i, &(p, q))| Point { at: start + i64::try_from(i).unwrap() * 3_500, lowest: p, median: p, quantity: q })
                .collect();
            let compared: Vec<Compared> = prices
                .iter()
                .enumerate()
                .map(|(i, &(_, q))| Compared { at: start + i64::try_from(i).unwrap() * 3_500, seconds: 3_500, sold: q, house_sold: q * 7 })
                .collect();
            let p = profile(&points, &compared, zone, i64::MIN).unwrap();
            prop_assert_eq!(p.hours.len(), 24);
            for h in &p.hours {
                if let Some(s) = h.lowest {
                    prop_assert!(s.low <= s.mid + 1e-9 && s.mid <= s.high + 1e-9);
                    prop_assert!(s.n >= MIN_DAYS);
                }
            }
            let size = Size { plot_w: 720.0, price_h: 200.0, gap: 10.0, sold_h: 60.0 };
            let c = band_chart(&p, size).unwrap();
            prop_assert!(c.levels.len() >= 2 && c.levels.len() <= 10, "{:?}", c.levels);
            prop_assert!(c.zero >= -0.1 && c.zero <= size.price_h + 0.1);
            for d in [&c.band, &c.line, &c.median] {
                for n in d.split(|ch: char| !(ch.is_ascii_digit() || ch == '.' || ch == ',' || ch == '-')).filter(|s| s.contains(',')) {
                    let (x, y) = n.split_once(',').unwrap();
                    let (x, y): (f64, f64) = (x.parse().unwrap(), y.parse().unwrap());
                    prop_assert!((-0.1..=size.plot_w + 0.1).contains(&x), "{x} in {d}");
                    prop_assert!((-0.1..=size.price_h + 0.1).contains(&y), "{y} in {d}");
                }
            }
            for s in &c.slots {
                prop_assert!(s.bar_y >= size.sold_top() - 0.1 && s.bar_y + s.bar_h <= size.bottom() + 0.1);
            }
            if let Some(h) = heatmap(&p, 720.0, 16.0) {
                for cell in &h.cells {
                    prop_assert!((0.0..=1.0).contains(&cell.strength));
                    prop_assert!(cell.x + h.cell_w <= h.width + 0.5 && cell.y + h.cell_h <= h.height + 0.1);
                }
            }
        }
    }
}
