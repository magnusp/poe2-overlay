//! Pure geometry for the price axis under the price verdict.
//!
//! Every fetched listing with a known price (`exalt_val > 0`) is a mark on a
//! log price scale, the verdict range is bracketed and labelled, and the mark's
//! age bucket selects its fill (fresh <= 12h, mid < 72h, old >= 72h).

use crate::trade::Verdict;
use crate::trade::Listing;

pub const WIDTH: f32 = 388.0;
pub const HEIGHT: f32 = 104.0;
pub const PAD_LEFT: f32 = 14.0;
pub const PAD_RIGHT: f32 = 14.0;
const AXIS_Y: f32 = 70.0;
const LANE_GAP: f32 = 11.0;
const LANE_STEP: f32 = 12.0;
const MAX_LANES: i32 = 3;
const TICK_GAP: f32 = 34.0;

/// The mark's fill/outline bucket by listed age.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgeKind {
    Fresh,
    Mid,
    Old,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AxisDot {
    pub cx: f32,
    pub cy: f32,
    pub kind: AgeKind,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AxisTick {
    pub x: f32,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PriceAxis {
    pub width: f32,
    pub height: f32,
    pub left: f32,
    pub right: f32,
    pub dots: Vec<AxisDot>,
    pub ticks: Vec<AxisTick>,
    pub bracket_start: f32,
    pub bracket_end: f32,
    pub label: String,
    pub label_x: f32,
    pub axis_y: f32,
}

/// Classify a listing's age for the axis fill.
pub fn age_kind(age_hours: Option<f64>) -> AgeKind {
    match age_hours {
        Some(h) if h >= 72.0 => AgeKind::Old,
        Some(h) if h <= 12.0 => AgeKind::Fresh,
        _ => AgeKind::Mid,
    }
}

/// Build the axis, or `None` without a verdict or any priced listing.
pub fn build_price_axis(
    listings: &[Listing],
    verdict: &Verdict,
    divine: Option<f64>,
) -> Option<PriceAxis> {
    let mut priced: Vec<&Listing> = listings.iter().filter(|l| l.exalt_val > 0.0).collect();
    if priced.is_empty() {
        return None;
    }
    priced.sort_by(|a, b| a.exalt_val.total_cmp(&b.exalt_val));
    let min = priced[0].exalt_val;
    let max = priced[priced.len() - 1].exalt_val;
    let lo = (min * 0.9).ln();
    let hi = (max * 1.08).ln();
    let x = |price: f64| {
        PAD_LEFT + (((price.ln() - lo) / (hi - lo)) as f32) * (WIDTH - PAD_LEFT - PAD_RIGHT)
    };

    let mut last_x = -99.0_f32;
    let mut level = 0_i32;
    let dots: Vec<AxisDot> = priced
        .iter()
        .map(|listing| {
            let px = x(listing.exalt_val);
            level = if px - last_x < LANE_GAP { level + 1 } else { 0 };
            if level == 0 {
                last_x = px;
            }
            let age = if listing.age.is_empty() {
                "at an unknown time".to_string()
            } else {
                listing.age.clone()
            };
            AxisDot {
                cx: last_x,
                cy: 58.0 - f32::from(level.min(MAX_LANES) as u8) * LANE_STEP,
                kind: age_kind(listing.age_hours),
                title: format!("{}, listed {age} ago", listing.display),
            }
        })
        .collect();

    // Verdict ends first, so a crowded axis drops outer ticks before the range.
    let mut ticks: Vec<AxisTick> = Vec::new();
    let candidates = [
        (verdict.low, unit_text(&verdict.low_display)),
        (verdict.high, unit_text(&verdict.high_display)),
        (min, axis_text(min, divine)),
        (max, axis_text(max, divine)),
    ];
    for (price, label) in candidates {
        let tx = x(price);
        if ticks.iter().all(|tick| (tick.x - tx).abs() >= TICK_GAP) {
            ticks.push(AxisTick { x: tx, label });
        }
    }

    let bracket_start = (x(verdict.low) - 8.0).max(2.0);
    let bracket_end = (x(verdict.high) + 8.0).min(WIDTH - 2.0);
    let label = unit_text(&verdict_text(verdict));
    let label_x = ((bracket_start + bracket_end) / 2.0).clamp(40.0, WIDTH - 40.0);

    Some(PriceAxis {
        width: WIDTH,
        height: HEIGHT,
        left: PAD_LEFT,
        right: PAD_RIGHT,
        dots,
        ticks,
        bracket_start,
        bracket_end,
        label,
        label_x,
        axis_y: AXIS_Y,
    })
}

/// The verdict as display text, e.g. `40–45 E` or `900 E – 1.06 D`.
pub fn verdict_text(verdict: &Verdict) -> String {
    if verdict.low_display == verdict.high_display {
        return verdict.low_display.clone();
    }
    let (a, ua) = split_display(&verdict.low_display);
    let (b, ub) = split_display(&verdict.high_display);
    if ua == ub {
        format!("{a}–{b} {ua}")
    } else {
        format!("{} – {}", verdict.low_display, verdict.high_display)
    }
}

fn split_display(display: &str) -> (&str, &str) {
    match display.rsplit_once(' ') {
        Some((amount, unit)) => (amount, unit),
        None => (display, ""),
    }
}

fn num(value: f64) -> String {
    if value >= 100.0 {
        format!("{}", (value * 10.0).round() / 10.0)
    } else {
        format!("{}", (value * 100.0).round() / 100.0)
    }
}

fn axis_text(value: f64, divine: Option<f64>) -> String {
    match divine {
        Some(d) if d > 0.0 && value >= d => format!("{} div", num(value / d)),
        _ => format!("{} ex", num(value)),
    }
}

fn unit_text(display: &str) -> String {
    display
        .replace(" E", " ex")
        .replace(" D", " div")
        .replace(" C", " c")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(price: f64, age_hours: Option<f64>) -> Listing {
        Listing {
            display: if price >= 900.0 {
                format!("{} D", (price / 1000.0 * 100.0).round() / 100.0)
            } else {
                format!("{price} E")
            },
            exalt_val: price,
            age: age_hours.map(|h| format!("{h}h")).unwrap_or_default(),
            age_hours,
        }
    }

    fn verdict(low: f64, high: f64) -> Verdict {
        Verdict {
            low,
            high,
            low_display: format!("{low} E"),
            high_display: format!("{high} E"),
            left_out: 0,
            left_out_from: None,
        }
    }

    #[test]
    fn unpriced_listings_are_excluded_and_the_rest_is_sorted() {
        let listings = vec![
            listing(50.0, Some(1.0)),
            listing(0.0, Some(1.0)),
            listing(20.0, Some(1.0)),
        ];
        let axis = build_price_axis(&listings, &verdict(20.0, 20.0), None).unwrap();
        assert_eq!(axis.dots.len(), 2);
        assert!(axis.dots[0].cx <= axis.dots[1].cx);
        assert!(build_price_axis(&[listing(0.0, None)], &verdict(1.0, 1.0), None).is_none());
    }

    #[test]
    fn x_positions_are_monotonic_with_price() {
        let listings = vec![listing(10.0, Some(1.0)), listing(20.0, Some(13.0)), listing(80.0, Some(72.0))];
        let axis = build_price_axis(&listings, &verdict(10.0, 20.0), None).unwrap();
        assert!(axis.dots.windows(2).all(|w| w[0].cx <= w[1].cx));
    }

    #[test]
    fn age_buckets_have_exact_12h_and_72h_boundaries() {
        assert_eq!(age_kind(Some(12.0)), AgeKind::Fresh);
        assert_eq!(age_kind(Some(12.0001)), AgeKind::Mid);
        assert_eq!(age_kind(Some(71.9999)), AgeKind::Mid);
        assert_eq!(age_kind(Some(72.0)), AgeKind::Old);
        assert_eq!(age_kind(None), AgeKind::Mid);
    }

    #[test]
    fn bracket_bounds_and_label_follow_the_verdict() {
        let listings = vec![listing(10.0, None), listing(40.0, None), listing(45.0, None)];
        let v = verdict(40.0, 45.0);
        let axis = build_price_axis(&listings, &v, None).unwrap();
        assert!(axis.bracket_start >= 2.0 && axis.bracket_end <= axis.width - 2.0);
        assert_eq!(axis.label, "40–45 ex");
        assert!(axis.label_x >= 40.0 && axis.label_x <= axis.width - 40.0);
        assert!(axis.ticks.iter().any(|t| t.label == "40 ex" || t.label == "40–45 ex"));
    }

    #[test]
    fn ticks_convert_divine_and_keep_verdict_ends_first() {
        let listings = vec![listing(900.0, None), listing(1000.0, None), listing(1100.0, None)];
        let mut v = verdict(900.0, 1000.0);
        v.low_display = "900 E".into();
        v.high_display = "1.06 D".into();
        let axis = build_price_axis(&listings, &v, Some(945.7)).unwrap();
        assert_eq!(axis.ticks[0].label, "900 ex");
        assert_eq!(axis.ticks[1].label, "1.06 div");
        // Outer ticks that crowd the range are dropped.
        assert!(axis.ticks.len() <= 4);
    }
}
