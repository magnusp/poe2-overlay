//! Pure rate-source selection rules for `Pricing::ensure_caches`.

use crate::trade::RateSource;

/// After poe.ninja answered nothing, should GGG's exchange digest be tried?
///
/// A stale-held poe.ninja source keeps serving its held rates when the league
/// did not change; only a missing held Ninja source or a league switch falls
/// back to the exchange digest.
pub fn should_try_exchange(league_changed: bool, held_source: Option<RateSource>) -> bool {
    league_changed || held_source != Some(RateSource::Ninja)
}

/// What a refresh attempt does to the held rates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateOutcome {
    /// A source answered; replace the held rates and record the source.
    Replace(RateSource),
    /// The league changed and nothing answered: drop to neutral seeds with no source.
    ResetSeeds,
    /// Keep the held rates (a held Ninja source stays on a failed refresh).
    Keep,
}

/// Decide the outcome after the fetch attempts.
pub fn rate_outcome(league_changed: bool, fetched: Option<RateSource>) -> RateOutcome {
    match fetched {
        Some(source) => RateOutcome::Replace(source),
        None if league_changed => RateOutcome::ResetSeeds,
        None => RateOutcome::Keep,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ninja_missing_with_no_held_ninja_falls_back_to_exchange() {
        assert!(should_try_exchange(false, None));
        assert!(should_try_exchange(false, Some(RateSource::Exchange)));
        assert_eq!(
            rate_outcome(false, Some(RateSource::Exchange)),
            RateOutcome::Replace(RateSource::Exchange)
        );
    }

    #[test]
    fn held_ninja_stale_keeps_ninja() {
        assert!(!should_try_exchange(false, Some(RateSource::Ninja)));
        assert_eq!(rate_outcome(false, None), RateOutcome::Keep);
    }

    #[test]
    fn league_change_tries_exchange_and_resets_to_seeds_on_failure() {
        assert!(should_try_exchange(true, Some(RateSource::Ninja)));
        assert_eq!(rate_outcome(true, None), RateOutcome::ResetSeeds);
        assert_eq!(
            rate_outcome(true, Some(RateSource::Exchange)),
            RateOutcome::Replace(RateSource::Exchange)
        );
    }
}
