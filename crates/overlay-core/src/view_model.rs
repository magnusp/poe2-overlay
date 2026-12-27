//! Small pure view-model helpers shared by the Rail panels.

use crate::trade::Verdict;
use crate::trade::StackValue;

/// The stale-listings line under a price verdict, or `None` when nothing was
/// left out. Names both the count and the cheapest left-out listing.
pub fn stale_note(verdict: &Verdict, left_out_age: Option<&str>) -> Option<String> {
    if verdict.left_out == 0 {
        return None;
    }
    let from = verdict.left_out_from.as_deref()?;
    let prefix = if verdict.left_out == 1 {
        "One cheaper at".to_string()
    } else {
        format!("{} cheaper, from", verdict.left_out)
    };
    let age = left_out_age
        .filter(|a| !a.is_empty())
        .map(|a| format!(", listed {a} ago"))
        .unwrap_or_default();
    Some(format!("{prefix} {from}{age}. Left out as stale."))
}

impl StackValue {
    /// The bulk stack line: shown only when the copied stack has more than one.
    pub fn stack_note(&self) -> Option<String> {
        (self.count > 1).then(|| {
            format!(
                "Your stack of {} is worth {}",
                self.count, self.total_display
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verdict(left_out: usize, from: Option<&str>) -> Verdict {
        Verdict {
            low: 40.0,
            high: 45.0,
            low_display: "40 E".into(),
            high_display: "45 E".into(),
            left_out,
            left_out_from: from.map(str::to_string),
        }
    }

    #[test]
    fn stale_note_names_count_and_cheapest_and_is_absent_when_none_left_out() {
        assert_eq!(stale_note(&verdict(0, None), None), None);
        assert_eq!(
            stale_note(&verdict(1, Some("18 E")), Some("3h")).as_deref(),
            Some("One cheaper at 18 E, listed 3h ago. Left out as stale.")
        );
        assert_eq!(
            stale_note(&verdict(3, Some("10 E")), None).as_deref(),
            Some("3 cheaper, from 10 E. Left out as stale.")
        );
    }

    #[test]
    fn stack_note_hides_count_one_and_shows_the_total_above_it() {
        let one = StackValue { count: 1, total: 158.88, total_display: "158.88 E".into() };
        assert_eq!(one.stack_note(), None);
        let many = StackValue { count: 12, total: 1906.56, total_display: "2.02 D".into() };
        assert_eq!(
            many.stack_note().as_deref(),
            Some("Your stack of 12 is worth 2.02 D")
        );
    }
}
