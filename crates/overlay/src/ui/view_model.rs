//! Pure view-model helpers for the Rail views.

use overlay_core::cheatsheet::Cheatsheet;
use overlay_core::craft::{CraftResult, FamilyView, RowView};
use overlay_core::trade::{BaseProp, ParsedStat, PriceSheet, Verdict};

pub const RANGE_PROPS: &[&str] = &[
    "ilvl",
    "gemLevel",
    "quality",
    "sockets",
    "gem_sockets",
    "dps",
    "pdps",
    "edps",
    "ar",
    "ev",
    "es",
    "block",
    "spirit",
    "map_tier",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterPart {
    pub text: String,
    pub is_mod: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterSummary {
    pub on: Vec<FilterPart>,
    pub total: usize,
}

/// "Name (Base Type)" split into its two tooltip lines.
pub fn split_name(full: &str) -> Vec<String> {
    if let Some(open) = full.rfind(" (") {
        if full.ends_with(')') && open > 0 {
            return vec![full[..open].to_string(), full[open + 2..full.len() - 1].to_string()];
        }
    }
    vec![full.to_string()]
}

/// Range property ids are edited as a min/max bound; option props are toggles.
pub fn is_range_prop(id: &str) -> bool {
    RANGE_PROPS.contains(&id)
}

pub fn prop_kind(id: &str) -> &'static str {
    match id {
        "class" => "Class",
        "rarity" => "Rarity",
        "base" => "Base type",
        "name" => "Name",
        "corrupted" | "mirrored" | "sanctified" | "identified" => "State",
        _ => "Filter",
    }
}

/// Bound kind for a row: reduced stats seed `max`; the rest `min`.
pub fn bound_kind(row: &BaseProp) -> &'static str {
    if row.min.is_empty() && !row.max.is_empty() && row.id != "map_tier" {
        "max"
    } else {
        "min"
    }
}

pub fn bound_text(row: &BaseProp) -> String {
    if !row.min.is_empty() && !row.max.is_empty() {
        if row.min == row.max {
            format!(" {}", row.min)
        } else {
            format!(" {}–{}", row.min, row.max)
        }
    } else if !row.min.is_empty() {
        format!(" {}+", row.min)
    } else if !row.max.is_empty() {
        format!(" up to {}", row.max)
    } else {
        String::new()
    }
}

fn short_prop(text: &str) -> String {
    let without_paren = match text.rfind(" (") {
        Some(pos) if text.ends_with(')') => &text[..pos],
        _ => text,
    };
    let trimmed = without_paren.trim_end();
    let mut end = trimmed.len();
    let bytes = trimmed.as_bytes();
    if end > 0 && bytes[end - 1] == b'%' {
        end -= 1;
    }
    let digits_end = end;
    while end > 0 && (bytes[end - 1].is_ascii_digit() || bytes[end - 1] == b'.') {
        end -= 1;
    }
    if end < digits_end {
        while end > 0 && (bytes[end - 1] == b' ' || bytes[end - 1] == b':') {
            end -= 1;
        }
        trimmed[..end].trim_end().to_string()
    } else {
        trimmed.to_string()
    }
}

fn short_stat(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let signed = (c == '+' || c == '-')
            && i + 1 < chars.len()
            && chars[i + 1].is_ascii_digit();
        if c.is_ascii_digit() || signed {
            if signed {
                i += 1;
            }
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            if i < chars.len() && chars[i] == '%' {
                i += 1;
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    let collapsed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed
        .strip_prefix("to ")
        .unwrap_or(&collapsed)
        .trim()
        .to_string()
}

/// The active filters folded into one sentence's parts.
pub fn filter_summary(stats: &[ParsedStat], props: &[BaseProp]) -> FilterSummary {
    let option_props: Vec<&BaseProp> = props.iter().filter(|b| !is_range_prop(&b.id)).collect();
    let range_props: Vec<&BaseProp> = props.iter().filter(|b| is_range_prop(&b.id)).collect();
    let mut on = Vec::new();
    for b in &option_props {
        if b.active {
            on.push(FilterPart { text: b.text.clone(), is_mod: false });
        }
    }
    for b in &range_props {
        if b.active {
            on.push(FilterPart {
                text: format!("{}{}", short_prop(&b.text), bound_text(b)),
                is_mod: false,
            });
        }
    }
    for s in stats {
        if s.active {
            on.push(FilterPart {
                text: format!(
                    "{}{}",
                    short_stat(&s.text),
                    bound_text(&BaseProp {
                        id: s.id.clone(),
                        text: s.text.clone(),
                        value: String::new(),
                        min: s.min.clone(),
                        max: s.max.clone(),
                        active: s.active,
                    })
                ),
                is_mod: true,
            });
        }
    }
    let total = option_props.len() + range_props.len() + stats.len();
    FilterSummary { on, total }
}

/// Price display tokens: numbers with `E`/`D`/`C` units are split so the view can
/// draw the coin and unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PriceSeg {
    Text(String),
    Amount { number: String, letter: String, unit: &'static str },
}

pub fn price_segments(text: &str) -> Vec<PriceSeg> {
    let unit = |letter: &str| match letter {
        "E" => Some("ex"),
        "D" => Some("div"),
        "C" => Some("c"),
        _ => None,
    };
    let bytes = text.as_bytes();
    let consume_number = |mut i: usize| {
        while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.' || bytes[i] == b',') {
            i += 1;
        }
        i
    };
    let mut out = Vec::new();
    let mut i = 0;
    let mut text_start = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let num_start = i;
            let mut end = consume_number(i);
            // Optional range form `40–45` or `12/13`; en dash is three UTF-8 bytes.
            let after_sep = if bytes.get(end) == Some(&b'/') {
                Some(end + 1)
            } else if bytes.get(end..end + 3) == Some(&[0xE2, 0x80, 0x93]) {
                Some(end + 3)
            } else {
                None
            };
            if let Some(after) = after_sep {
                if after < bytes.len() && bytes[after].is_ascii_digit() {
                    end = consume_number(after);
                }
            }
            if end + 2 <= bytes.len()
                && bytes[end] == b' '
                && unit(&text[end + 1..end + 2]).is_some()
                && (end + 2 == bytes.len() || !bytes[end + 2].is_ascii_alphanumeric())
            {
                if text_start < num_start {
                    out.push(PriceSeg::Text(text[text_start..num_start].to_string()));
                }
                let letter = &text[end + 1..end + 2];
                out.push(PriceSeg::Amount {
                    number: text[num_start..end].to_string(),
                    letter: letter.to_string(),
                    unit: unit(letter).unwrap(),
                });
                i = end + 2;
                text_start = i;
                continue;
            }
            i = end.max(i + 1);
            continue;
        }
        i += 1;
    }
    if text_start < text.len() {
        out.push(PriceSeg::Text(text[text_start..].to_string()));
    }
    out
}

/// Sheet filter: case and apostrophe insensitive, matching poe.ninja ids.
pub fn filtered_sheet_entries<'a>(
    sheet: &'a PriceSheet,
    filter: &str,
) -> Vec<&'a overlay_core::trade::SheetEntry> {
    let query = filter.to_lowercase().replace('\'', "");
    let query = query.trim();
    if query.is_empty() {
        return sheet.entries.iter().collect();
    }
    sheet
        .entries
        .iter()
        .filter(|e| e.name.to_lowercase().replace('\'', "").contains(query))
        .collect()
}

/// "on it T3 · reaches T1 · worn T2" for a wish-list row.
pub fn craft_tier_line(row: &RowView) -> String {
    let on = match row.on_item {
        Some(t) => format!("on it T{t}"),
        None => "not on it".to_string(),
    };
    let reach = if let Some(t) = row.reach {
        format!("reaches T{t}")
    } else if row.tiers > 0 {
        "item level too low".to_string()
    } else {
        "never rolls here".to_string()
    };
    let worn = if row.worn.is_empty() {
        String::new()
    } else {
        let tiers = row
            .worn
            .iter()
            .map(|t| t.map(|n| format!("T{n}")).unwrap_or_else(|| "none".into()))
            .collect::<Vec<_>>()
            .join(" / ");
        format!(" · worn {tiers}")
    };
    format!("{on} · {reach}{worn}")
}

pub fn craft_dps_text(craft: &CraftResult) -> String {
    let Some(dps) = craft.dps else { return String::new() };
    let worn: Vec<String> = craft
        .worn
        .iter()
        .filter_map(|w| w.dps.map(|d| format!("{}", d.round() as i64)))
        .collect();
    if worn.is_empty() {
        format!("DPS {}", dps.round() as i64)
    } else {
        format!("DPS {} · worn {}", dps.round() as i64, worn.join(" / "))
    }
}

pub fn craft_new_hits<'a>(rows: &[RowView], hits: &'a [FamilyView]) -> Vec<&'a FamilyView> {
    hits.iter()
        .filter(|h| !rows.iter().any(|r| r.family == h.family))
        .take(8)
        .collect()
}

pub fn group_title(group: &str) -> &'static str {
    match group {
        "certain" => "Certain: adds a missing mod at its minimum tier",
        "narrowing" => "Narrowing: only the higher tiers can roll",
        _ => "Random",
    }
}

pub fn verdict_range(v: &Verdict) -> String {
    overlay_core::price_axis::verdict_text(v)
}

/// Total lines available in the cheat-sheet (sanity for the header).
pub fn cheatsheet_row_count(sheet: &Cheatsheet) -> usize {
    sheet.categories.iter().map(|c| c.patterns.len()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use overlay_core::trade::{Market, SheetEntry};

    fn stat(text: &str, active: bool) -> ParsedStat {
        ParsedStat {
            id: "s".into(),
            text: text.into(),
            tier: None,
            value: None,
            min: if active { "30".into() } else { String::new() },
            max: String::new(),
            active,
        }
    }

    fn prop(id: &str, text: &str, min: &str, max: &str, active: bool) -> BaseProp {
        BaseProp {
            id: id.into(),
            text: text.into(),
            value: String::new(),
            min: min.into(),
            max: max.into(),
            active,
        }
    }

    #[test]
    fn filter_summary_marks_mods_and_bounds_like_the_sentence() {
        let stats = vec![stat("+38% to Cold Resistance", true), stat("+10 to Strength", true)];
        let props = vec![
            prop("class", "Gloves", "", "", true),
            prop("dps", "Total DPS 235.8", "212", "", true),
            prop("block", "Block chance 36%", "", "40", false),
        ];
        let summary = filter_summary(&stats, &props);
        assert_eq!(summary.total, 5);
        assert_eq!(
            summary.on,
            vec![
                FilterPart { text: "Gloves".into(), is_mod: false },
                FilterPart { text: "Total DPS 212+".into(), is_mod: false },
                FilterPart { text: "Cold Resistance 30+".into(), is_mod: true },
                FilterPart { text: "Strength 30+".into(), is_mod: true },
            ]
        );
    }

    #[test]
    fn name_split_and_prop_kind() {
        assert_eq!(split_name("Doom Shell (Vaal Regalia)"), ["Doom Shell", "Vaal Regalia"]);
        assert_eq!(split_name("Chaos Orb"), ["Chaos Orb"]);
        assert_eq!(split_name("Waystone (Tier 15)"), ["Waystone", "Tier 15"]);
        assert_eq!(prop_kind("class"), "Class");
        assert_eq!(prop_kind("corrupted"), "State");
        assert!(is_range_prop("map_tier"));
        assert!(!is_range_prop("rarity"));
        assert_eq!(bound_kind(&prop("block", "Block", "", "40", true)), "max");
        assert_eq!(bound_kind(&prop("map_tier", "Tier", "15", "15", true)), "min");
    }

    #[test]
    fn price_segments_draw_coins_for_e_d_c_and_leave_others() {
        assert_eq!(
            price_segments("40–45 E"),
            vec![PriceSeg::Amount { number: "40–45".into(), letter: "E".into(), unit: "ex" }]
        );
        assert!(matches!(
            &price_segments("12 C (1.55 E)")[..],
            [PriceSeg::Amount { number, letter, unit: "c" }, PriceSeg::Text(t), PriceSeg::Amount { letter: l2, unit: "ex", .. }, PriceSeg::Text(tail)]
                if number == "12" && letter == "C" && t == " (" && l2 == "E" && tail == ")"
        ));
        assert_eq!(price_segments("5 A").len(), 1);
    }

    #[test]
    fn sheet_filter_ignores_case_and_apostrophes() {
        let sheet = PriceSheet {
            league: "Standard".into(),
            category: "Uniques".into(),
            groups: Vec::new(),
            entries: vec![
                SheetEntry { name: "Craiceanns".into(), display: "1 D".into(), exalt_val: 1000.0 },
                SheetEntry { name: "Annulment".into(), display: "2 E".into(), exalt_val: 2.0 },
            ],
            rates: None,
            market: Market {
                league: "Standard".into(),
                leagues: vec![],
                divine: None,
                chaos: None,
                rates_age_mins: None,
                rates_source: None,
            },
        };
        assert_eq!(filtered_sheet_entries(&sheet, "Craiceann's").len(), 1);
        assert_eq!(filtered_sheet_entries(&sheet, "ANNUL").len(), 1);
        assert_eq!(filtered_sheet_entries(&sheet, "").len(), 2);
    }

    #[test]
    fn craft_tier_line_and_dps_and_hits() {
        let row = RowView {
            family: "ChaosResistance".into(),
            label: "Chaos Resistance".into(),
            need: overlay_core::item_engine::wish::Need::Nice,
            min_tier: None,
            tiers: 6,
            on_item: Some(3),
            reach: Some(1),
            worn: vec![Some(2), None],
        };
        assert_eq!(craft_tier_line(&row), "on it T3 · reaches T1 · worn T2 / none");
        let hit = FamilyView { family: "Life".into(), label: "Life".into(), side: "prefix", tiers: 5 };
        let dup = FamilyView { family: "ChaosResistance".into(), label: "CR".into(), side: "suffix", tiers: 6 };
        let rows = [row];
        let hits = [hit, dup];
        let new = craft_new_hits(&rows, &hits);
        assert_eq!(new.len(), 1);
        assert_eq!(new[0].family, "Life");
    }

    #[test]
    fn cheatsheet_has_rows() {
        assert!(cheatsheet_row_count(&overlay_core::cheatsheet::cheatsheet()) >= 10);
    }
}
