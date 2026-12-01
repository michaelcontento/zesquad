//! Link-preview cards: the pictures chat apps and social sites show for a shared link (Open
//! Graph's `og:image`), drawn as SVG here and turned into PNG by the server. 1200 by 630, the
//! size they all crop to, in the site's dark colours with Inter as the font (the server has it).

use std::fmt::Write as _;

use crate::auctions::Money;
use crate::sparkline::Sparkline;

pub const WIDTH: u32 = 1200;
pub const HEIGHT: u32 = 630;

/// How far everything stays from the edges.
const MARGIN: f64 = 72.0;
const BG: &str = "#15140f";
const TEXT: &str = "#ece8dc";
const MUTED: &str = "#a39d8d";
const LINE: &str = "#34312a";
const ACCENT: &str = "#e0a63a";
const UP: &str = "#4ac26b";
const DOWN: &str = "#ff6b6b";

/// The href an item card's icon is asked for by; the server hands over the icon's bytes for it.
pub const ICON_HREF: &str = "icon";

/// What an item's card shows.
#[derive(Debug, Clone, Default)]
pub struct ItemCard {
    pub name: String,
    /// As the item data says it: `EPIC`, `RARE`, ...; empty when unknown.
    pub quality: String,
    /// Whether the server has the icon to draw ([`ICON_HREF`]).
    pub icon: bool,
    /// The house: `Europe · Alliance PvE`.
    pub place: String,
    /// The latest snapshot's median; `None` when it isn't on sale.
    pub price: Option<Money>,
    /// Over the last 24 hours: `−3%`, and whether it went up.
    pub change: Option<(String, bool)>,
    /// `≈232 sold a day`, `143 on sale`: small facts after the change.
    pub facts: Vec<String>,
    /// The last 7 days' medians, drawn [`LINE_WIDTH`] by [`LINE_HEIGHT`].
    pub line: Option<Sparkline>,
    /// When the price is from: `Mon 1 Dec, 14:23 CET`.
    pub taken: String,
}

/// The price line's size on an item card.
pub const LINE_WIDTH: f64 = 1056.0;
pub const LINE_HEIGHT: f64 = 120.0;
/// Where the price line's box starts, from the top.
const LINE_TOP: f64 = 432.0;

/// An item's card as SVG.
#[must_use]
pub fn item(card: &ItemCard) -> String {
    let mut svg = open(&quality_colour(&card.quality), true);
    let text_x = if card.icon { MARGIN + 136.0 } else { MARGIN };
    if card.icon {
        let _ = write!(
            svg,
            r#"<clipPath id="i"><rect x="{MARGIN}" y="{MARGIN}" width="112" height="112" rx="14"/></clipPath><image href="{ICON_HREF}" x="{MARGIN}" y="{MARGIN}" width="112" height="112" clip-path="url(#i)"/><rect x="{MARGIN}" y="{MARGIN}" width="112" height="112" rx="14" fill="none" stroke="{}" stroke-width="3"/>"#,
            quality_colour(&card.quality)
        );
    }
    let name_room = f64::from(WIDTH) - text_x - MARGIN - 190.0;
    let (name, size) = fit(&card.name, name_room, 64.0, 30.0);
    svg.push_str(&text(
        (text_x, MARGIN + 66.0),
        size,
        true,
        &quality_colour(&card.quality),
        &name,
    ));
    svg.push_str(&text(
        (text_x, MARGIN + 108.0),
        30.0,
        false,
        MUTED,
        &card.place,
    ));

    match card.price {
        Some(price) => {
            let _ = write!(
                svg,
                r#"<text x="{MARGIN}" y="340" font-size="104" font-weight="700" fill="{TEXT}">"#
            );
            for (i, (n, coin, letter)) in price.coins().into_iter().enumerate() {
                let gap = if i == 0 { "" } else { " " };
                let _ = write!(
                    svg,
                    r#"<tspan>{gap}{n}</tspan><tspan fill="{}">{letter}</tspan>"#,
                    coin_colour(coin)
                );
            }
            svg.push_str("</text>");
        }
        None => svg.push_str(&text((MARGIN, 330.0), 64.0, true, MUTED, "Not on sale")),
    }
    let mut facts = format!(r#"<text x="{MARGIN}" y="398" font-size="32" fill="{MUTED}">"#);
    let mut first = true;
    if let Some((change, up)) = &card.change {
        let colour = if *up { UP } else { DOWN };
        let _ = write!(
            facts,
            r#"<tspan fill="{colour}" font-weight="700">{}</tspan><tspan> in 24 hours</tspan>"#,
            escape(change)
        );
        first = false;
    }
    for fact in &card.facts {
        let dot = if first { "" } else { "  ·  " };
        let _ = write!(facts, "<tspan>{dot}{}</tspan>", escape(fact));
        first = false;
    }
    facts.push_str("</text>");
    svg.push_str(&facts);

    if let Some(line) = &card.line {
        let bottom = LINE_TOP + LINE_HEIGHT;
        let right = MARGIN + LINE_WIDTH;
        let _ = write!(
            svg,
            r#"<g transform="translate({MARGIN} {LINE_TOP})"><path d="{path} L{x},{LINE_HEIGHT} L{start},{LINE_HEIGHT} Z" fill="{ACCENT}" fill-opacity="0.14"/><path d="{path}" fill="none" stroke="{ACCENT}" stroke-width="4" stroke-linejoin="round" stroke-linecap="round"/><circle cx="{x}" cy="{y}" r="8" fill="{ACCENT}"/></g><line x1="{MARGIN}" x2="{right}" y1="{bottom}" y2="{bottom}" stroke="{LINE}" stroke-width="2"/>"#,
            path = line.path,
            x = line.last_x,
            y = line.last_y,
            start = line
                .path
                .split([' ', ','])
                .next()
                .unwrap_or("M0")
                .trim_start_matches('M'),
        );
    }
    let footer = if card.taken.is_empty() {
        "Last 7 days".to_owned()
    } else {
        format!("Last 7 days · latest snapshot {}", card.taken)
    };
    svg.push_str(&text((MARGIN, 596.0), 24.0, false, MUTED, &footer));
    close(svg)
}

/// What a squad's card shows. No character names: a card is kept for good wherever it was
/// shared, and a squad can go private later.
#[derive(Debug, Clone, Default)]
pub struct SquadCard {
    pub name: String,
    /// `6 characters · 5 at level 60 · 6 Alliance`.
    pub summary: String,
    /// How many of each class, most first: the class's key (`warrior`, for the colour; empty
    /// when unknown), its name, and the count.
    pub classes: Vec<(String, String, usize)>,
}

/// How far apart the class chips are, and how tall.
const CHIP_GAP: f64 = 18.0;
const CHIP_HEIGHT: f64 = 64.0;

/// A squad's card as SVG.
#[must_use]
pub fn squad(card: &SquadCard) -> String {
    let mut svg = open(ACCENT, true);
    let (name, size) = fit(
        &card.name,
        f64::from(WIDTH) - 2.0 * MARGIN - 190.0,
        72.0,
        40.0,
    );
    svg.push_str(&text((MARGIN, MARGIN + 66.0), size, true, TEXT, &name));
    svg.push_str(&text(
        (MARGIN, MARGIN + 116.0),
        32.0,
        false,
        MUTED,
        &card.summary,
    ));
    // A chip a class, in its colour, row after row while they fit.
    let right = f64::from(WIDTH) - MARGIN;
    let (mut x, mut y) = (MARGIN, 290.0);
    for (key, class, n) in &card.classes {
        let label = format!("{n} {class}");
        // Bold digits and capitals at 30 pixels run about 16 a character.
        #[allow(clippy::cast_precision_loss)] // short labels
        let width = label.chars().count() as f64 * 16.0 + 48.0;
        if x + width > right {
            x = MARGIN;
            y += CHIP_HEIGHT + CHIP_GAP;
        }
        if y + CHIP_HEIGHT > f64::from(HEIGHT) - 40.0 {
            break;
        }
        let colour = class_colour(key);
        let _ = write!(
            svg,
            r#"<rect x="{x}" y="{y}" width="{width}" height="{CHIP_HEIGHT}" rx="32" fill="{colour}" fill-opacity="0.12" stroke="{colour}" stroke-width="2"/><text x="{tx}" y="{ty}" font-size="30" font-weight="700" fill="{colour}">{}</text>"#,
            escape(&label),
            tx = x + 24.0,
            ty = y + 43.0,
        );
        x += width + CHIP_GAP;
    }
    close(svg)
}

/// The site's own card, for pages without one of their own.
#[must_use]
pub fn site() -> String {
    let mut svg = open(ACCENT, false);
    let _ = write!(
        svg,
        r#"<text x="{MARGIN}" y="250" font-size="120" font-weight="700" fill="{ACCENT}">zesquad</text>"#
    );
    svg.push_str(&text(
        (MARGIN, 330.0),
        44.0,
        true,
        TEXT,
        "Squads and auction prices for WoW: Forever",
    ));
    svg.push_str(&text(
        (MARGIN, 400.0),
        32.0,
        false,
        MUTED,
        "The characters you play with, with their Armory details,",
    ));
    svg.push_str(&text(
        (MARGIN, 446.0),
        32.0,
        false,
        MUTED,
        "and what items sell for, hour by hour.",
    ));
    close(svg)
}

/// The SVG's start: the background, a band along the top in `band`'s colour, and with
/// `named` the site's name in the corner.
fn open(band: &str, named: bool) -> String {
    let right = f64::from(WIDTH) - MARGIN;
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" viewBox="0 0 {WIDTH} {HEIGHT}" font-family="Inter"><rect width="{WIDTH}" height="{HEIGHT}" fill="{BG}"/><rect width="{WIDTH}" height="10" fill="{band}"/>"#
    );
    if named {
        let _ = write!(
            svg,
            r#"<text x="{right}" y="{y}" font-size="30" font-weight="700" fill="{ACCENT}" text-anchor="end">zesquad</text>"#,
            y = MARGIN + 30.0
        );
    }
    svg
}

fn close(mut svg: String) -> String {
    svg.push_str("</svg>");
    svg
}

/// A line of text at `(x, y)` (its baseline).
fn text((x, y): (f64, f64), size: f64, bold: bool, fill: &str, content: &str) -> String {
    let weight = if bold { 700 } else { 400 };
    format!(
        r#"<text x="{x}" y="{y}" font-size="{size}" font-weight="{weight}" fill="{fill}">{}</text>"#,
        escape(content)
    )
}

/// Inter's glyphs average about this much of the font size across, bold a bit more; enough
/// to keep a line inside its room without measuring it.
const ADVANCE: f64 = 0.6;

/// `text` at the largest size from `max` down to `min` that fits in `room` pixels, cut short
/// with `…` when even `min` doesn't.
#[must_use]
pub fn fit(text: &str, room: f64, max: f64, min: f64) -> (String, f64) {
    #[allow(clippy::cast_precision_loss)] // names are short
    let chars = text.chars().count() as f64;
    let size = (room / (chars * ADVANCE)).clamp(min, max);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a small positive count
    let fits = (room / (size * ADVANCE)) as usize;
    if text.chars().count() <= fits {
        (text.to_owned(), size)
    } else {
        let cut: String = text.chars().take(fits.saturating_sub(1)).collect();
        (format!("{}…", cut.trim_end()), size)
    }
}

/// `s` safe inside SVG text and attributes.
#[must_use]
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            // Control characters aren't allowed in XML.
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// An item quality's colour, as the game shows it on a dark background.
fn quality_colour(quality: &str) -> String {
    match quality.to_ascii_lowercase().as_str() {
        "poor" => "#9d9d9d",
        "uncommon" => "#1eff00",
        "rare" => "#3a9bff",
        "epic" => "#b65cff",
        "legendary" => "#ff8000",
        _ => TEXT,
    }
    .to_owned()
}

/// A class's colour, as the site's dark theme has it.
fn class_colour(class: &str) -> &'static str {
    match class {
        "warrior" => "#c69b6d",
        "paladin" => "#f48cba",
        "hunter" => "#aad372",
        "rogue" => "#fff468",
        "priest" => "#ffffff",
        "shaman" => "#3a9bff",
        "mage" => "#3fc7eb",
        "warlock" => "#8788ee",
        "druid" => "#ff7c0a",
        _ => TEXT,
    }
}

fn coin_colour(coin: &str) -> &'static str {
    match coin {
        "gold" => "#e9b62c",
        "silver" => "#c3c7cf",
        _ => "#c8743c",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn item_cards_show_the_price_in_coins_and_the_change() {
        let svg = item(&ItemCard {
            name: "Mooncloth".into(),
            quality: "COMMON".into(),
            place: "Europe · Alliance PvE".into(),
            price: Some(Money::from_copper(603_000)),
            change: Some(("−3%".into(), false)),
            facts: vec!["≈232 sold a day".into()],
            taken: "Mon 1 Dec, 14:23 CET".into(),
            ..ItemCard::default()
        });
        assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"));
        assert!(svg.contains(">Mooncloth</text>"), "{svg}");
        assert!(
            svg.contains(r##"<tspan>60</tspan><tspan fill="#e9b62c">g</tspan><tspan> 30</tspan><tspan fill="#c3c7cf">s</tspan>"##),
            "{svg}"
        );
        assert!(svg.contains(r##"<tspan fill="#ff6b6b" font-weight="700">−3%</tspan>"##));
        assert!(svg.contains("  ·  ≈232 sold a day"));
        assert!(svg.contains("latest snapshot Mon 1 Dec, 14:23 CET"));
        // No icon asked for, none drawn.
        assert!(!svg.contains("<image"));
    }

    #[test]
    fn item_cards_without_a_price_say_so() {
        let svg = item(&ItemCard {
            name: "Made-up Item".into(),
            icon: true,
            ..ItemCard::default()
        });
        assert!(svg.contains(">Not on sale</text>"));
        assert!(svg.contains(r#"<image href="icon""#));
    }

    #[test]
    fn squad_cards_count_classes_and_name_nobody() {
        let svg = squad(&SquadCard {
            name: "Thursday <raiders>".into(),
            summary: "5 characters".into(),
            classes: vec![
                ("warrior".into(), "Warrior".into(), 3),
                ("mage".into(), "Mage".into(), 2),
            ],
        });
        assert!(svg.contains(">Thursday &lt;raiders&gt;</text>"), "{svg}");
        assert!(
            svg.contains(r##"fill="#c69b6d">3 Warrior</text>"##),
            "{svg}"
        );
        assert!(svg.contains(r##"fill="#3fc7eb">2 Mage</text>"##), "{svg}");
    }

    #[test]
    fn long_names_shrink_then_get_cut() {
        assert_eq!(
            fit("Mooncloth", 700.0, 64.0, 36.0),
            ("Mooncloth".into(), 64.0)
        );
        // An item card's room for the name, beside the icon.
        let (name, size) = fit("Pattern: Skulker's Leather Gauntlets", 730.0, 64.0, 30.0);
        assert!((30.0..64.0).contains(&size));
        assert_eq!(name, "Pattern: Skulker's Leather Gauntlets");
        let (name, size) = fit(&"x".repeat(100), 700.0, 64.0, 36.0);
        assert!((size - 36.0).abs() < f64::EPSILON);
        assert!(name.ends_with('…') && name.chars().count() < 100);
    }

    proptest! {
        #[test]
        fn anything_typed_stays_text(name in "\\PC{0,80}") {
            let svg = squad(&SquadCard { name: name.clone(), ..SquadCard::default() });
            // Nothing from the name opens an element of its own.
            prop_assert_eq!(svg.matches('<').count(), squad(&SquadCard::default()).matches('<').count());
            let (fitted, _) = fit(&name, 700.0, 64.0, 36.0);
            prop_assert!(fitted.chars().count() <= name.chars().count().max(1));
        }
    }
}
