//! Token limits for a connection, and the limits on how many tools one turn may call.

use chrono::{Datelike, Months, NaiveDate};
use serde::{Deserialize, Serialize};

/// The shares of a limit at which the user is warned, in percent.
const WARNING_PERCENTS: [u64; 3] = [50, 75, 90];

/// The most tokens a connection may use. `None` is unlimited.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TokenLimits {
    pub daily: Option<u64>,
    pub monthly: Option<u64>,
}

/// The tokens a connection has used in the current calendar day and month.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TokenTotals {
    pub today: u64,
    pub this_month: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    Day,
    Month,
}

impl TokenLimits {
    /// The period whose limit is used up. The month is reported when both are, as it lasts longer.
    pub fn exhausted(&self, used: TokenTotals) -> Option<Period> {
        if self.monthly.is_some_and(|limit| used.this_month >= limit) {
            Some(Period::Month)
        } else if self.daily.is_some_and(|limit| used.today >= limit) {
            Some(Period::Day)
        } else {
            None
        }
    }

    /// The warnings due for going from `before` to `after`: for each period, the highest share newly reached.
    pub fn warnings(&self, before: TokenTotals, after: TokenTotals) -> Vec<(Period, u64)> {
        [(Period::Day, self.daily, before.today, after.today), (Period::Month, self.monthly, before.this_month, after.this_month)]
            .into_iter()
            .filter_map(|(period, limit, before, after)| {
                let limit = limit.filter(|limit| *limit > 0)?;
                // Past the limit the error says it all.
                if after >= limit {
                    return None;
                }
                WARNING_PERCENTS
                    .iter()
                    .rev()
                    .find(|percent| {
                        let mark = (u128::from(limit) * u128::from(**percent)).div_ceil(100);
                        u128::from(before) < mark && u128::from(after) >= mark
                    })
                    .map(|percent| (period, *percent))
            })
            .collect()
    }
}

pub fn warning_message(provider: &str, period: Period, percent: u64) -> String {
    let span = match period {
        Period::Day => "today",
        Period::Month => "this month",
    };
    format!("Provider {provider} has used {percent}% of its token limit for {span}.")
}

/// Why a request was not sent. Another provider is suggested only when there is one to switch to.
pub fn exhausted_message(provider: &str, period: Period, today: NaiveDate, another_available: bool) -> String {
    let switch = if another_available { " or switch to a different provider" } else { "" };
    match period {
        Period::Day => format!(
            "Provider {provider} has hit its maximum token usage for today. Try again after midnight{switch}."
        ),
        Period::Month => {
            let next = today.with_day(1).and_then(|first| first.checked_add_months(Months::new(1))).unwrap_or(today);
            format!(
                "Provider {provider} has hit its maximum token usage for this month. Try again on {}{switch}.",
                next.format("%B %-d")
            )
        }
    }
}

/// How many tools one turn may call, in all and of the same name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CallLimits {
    pub per_turn: u32,
    pub per_tool: u32,
}

impl Default for CallLimits {
    fn default() -> Self {
        Self { per_turn: 50, per_tool: 10 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn totals(today: u64, this_month: u64) -> TokenTotals {
        TokenTotals { today, this_month }
    }

    #[test]
    fn the_longer_limit_wins_and_blank_limits_are_unlimited() {
        let limits = TokenLimits { daily: Some(100), monthly: Some(1000) };
        assert_eq!(limits.exhausted(totals(99, 999)), None);
        assert_eq!(limits.exhausted(totals(100, 999)), Some(Period::Day));
        assert_eq!(limits.exhausted(totals(100, 1000)), Some(Period::Month));
        assert_eq!(TokenLimits::default().exhausted(totals(u64::MAX, u64::MAX)), None);
    }

    #[test]
    fn one_warning_for_the_highest_mark_crossed() {
        let limits = TokenLimits { daily: Some(100), monthly: None };
        assert_eq!(limits.warnings(totals(40, 0), totals(80, 0)), vec![(Period::Day, 75)]);
        assert_eq!(limits.warnings(totals(80, 0), totals(85, 0)), vec![]);
        assert_eq!(limits.warnings(totals(85, 0), totals(90, 0)), vec![(Period::Day, 90)]);
        assert_eq!(limits.warnings(totals(95, 0), totals(120, 0)), vec![]);
    }

    #[test]
    fn messages_suggest_switching_only_when_possible() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        assert_eq!(
            exhausted_message("Claude", Period::Day, day, false),
            "Provider Claude has hit its maximum token usage for today. Try again after midnight."
        );
        assert_eq!(
            exhausted_message("Claude", Period::Month, day, true),
            "Provider Claude has hit its maximum token usage for this month. Try again on January 1 or switch to a different provider."
        );
    }
}
