//! Pure status-line view model: league picker plus rate display.
//!
//! Seed rates convert prices internally but are never shown as market rates.
//! The rate line appears only once a source (poe.ninja or GGG's exchange
//! digest) has answered.

use crate::trade::{Market, RateSource};

/// What the status line shows for rates.
#[derive(Debug, Clone, PartialEq)]
pub enum RatesDisplay {
    /// No source has answered yet; show only the absence line.
    Absent { label: String },
    /// A source answered; show the div/chaos rates and optional source/age.
    Ready {
        divine: String,
        chaos: String,
        source: RateSource,
        /// `GGG` for exchange-digest rates; `None` for poe.ninja.
        marker: Option<&'static str>,
        /// Shown only once the rates are older than the 15-minute refresh.
        age: Option<String>,
        tooltip: String,
    },
}

/// Everything the status line renders.
#[derive(Debug, Clone, PartialEq)]
pub struct StatusLineModel {
    pub league: String,
    pub leagues: Vec<String>,
    pub rates: RatesDisplay,
}

impl Market {
    /// The status-line view of this market snapshot.
    pub fn status_line(&self) -> StatusLineModel {
        let rates = match (self.rates_source, self.divine, self.chaos) {
            (Some(source), Some(divine), Some(chaos)) => {
                let age_mins = self.rates_age_mins.unwrap_or(0);
                let age_text = if age_mins == 0 {
                    "just now".to_string()
                } else {
                    format!("{age_mins} min ago")
                };
                let tooltip = match source {
                    RateSource::Exchange => format!(
                        "Rates from GGG's Currency Exchange (last 3 hours; poe.ninja has none for this league yet), fetched {age_text}"
                    ),
                    RateSource::Ninja => format!("Rates from poe.ninja, fetched {age_text}"),
                };
                RatesDisplay::Ready {
                    divine: format_rate(divine),
                    chaos: format_rate(chaos),
                    source,
                    marker: (source == RateSource::Exchange).then_some("GGG"),
                    age: (age_mins > 15).then(|| format!("rates {age_text}")),
                    tooltip,
                }
            }
            _ => RatesDisplay::Absent {
                label: "No rates yet".to_string(),
            },
        };
        StatusLineModel {
            league: self.league.clone(),
            leagues: self.leagues.clone(),
            rates,
        }
    }
}

/// Rate number display: one decimal at or above 100, two decimals below.
fn format_rate(value: f64) -> String {
    if value >= 100.0 {
        let rounded = (value * 10.0).round() / 10.0;
        format!("{rounded}")
    } else {
        let rounded = (value * 100.0).round() / 100.0;
        format!("{rounded}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn market(divine: Option<f64>, chaos: Option<f64>, source: Option<RateSource>, age: Option<u64>) -> Market {
        Market {
            league: "Standard".to_string(),
            leagues: vec!["Standard".to_string(), "Hardcore".to_string()],
            divine,
            chaos,
            rates_age_mins: age,
            rates_source: source,
        }
    }

    #[test]
    fn seed_rates_are_hidden_and_absent_says_no_rates_yet() {
        let model = market(Some(1144.0), Some(188.1), None, None).status_line();
        assert_eq!(model.rates, RatesDisplay::Absent { label: "No rates yet".into() });
        assert_eq!(model.league, "Standard");
        assert_eq!(model.leagues, ["Standard", "Hardcore"]);
    }

    #[test]
    fn ninja_rates_have_no_marker_and_formatted_values() {
        let model = market(Some(945.7), Some(158.88), Some(RateSource::Ninja), Some(4)).status_line();
        match model.rates {
            RatesDisplay::Ready { divine, chaos, source, marker, age, tooltip } => {
                assert_eq!((divine.as_str(), chaos.as_str()), ("945.7", "158.9"));
                assert_eq!(source, RateSource::Ninja);
                assert_eq!(marker, None);
                assert_eq!(age, None);
                assert!(tooltip.starts_with("Rates from poe.ninja, fetched 4 min ago"));
            }
            other => panic!("expected ready rates, got {other:?}"),
        }
    }

    #[test]
    fn exchange_rates_mark_ggg_and_describe_the_digest() {
        let model = market(Some(1000.0), Some(150.0), Some(RateSource::Exchange), Some(0)).status_line();
        match model.rates {
            RatesDisplay::Ready { source, marker, age, tooltip, .. } => {
                assert_eq!(source, RateSource::Exchange);
                assert_eq!(marker, Some("GGG"));
                assert_eq!(age, None);
                assert!(tooltip.contains("GGG's Currency Exchange"));
                assert!(tooltip.ends_with("fetched just now"));
            }
            other => panic!("expected ready rates, got {other:?}"),
        }
    }

    #[test]
    fn age_shows_only_after_the_fifteen_minute_refresh() {
        let at_15 = market(Some(945.7), Some(158.88), Some(RateSource::Ninja), Some(15)).status_line();
        assert!(matches!(at_15.rates, RatesDisplay::Ready { age: None, .. }));
        let at_16 = market(Some(945.7), Some(158.88), Some(RateSource::Ninja), Some(16)).status_line();
        assert!(matches!(at_16.rates, RatesDisplay::Ready { age: Some(ref a), .. } if a == "rates 16 min ago"));
    }
}
