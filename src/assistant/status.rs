//! How a connection is doing, and the words and colors that show it.

use akhsia_ai::error::ErrorKind;
use akhsia_ai::limits::{TokenLimits, TokenTotals};

/// The share of a token limit from which a connection is marked as needing attention, in percent.
const ATTENTION_PERCENT: u128 = 75;

/// What the last check of a connection found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Status {
    #[default]
    Unknown,
    Checking,
    Ready,
    Problem { kind: ErrorKind, message: String },
}

/// The color of the light beside a connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Indicator {
    /// Light grey.
    Unknown,
    /// Green.
    Good,
    /// Orange.
    Warning,
    /// Red.
    Problem,
}

fn near(limit: Option<u64>, used: u64) -> bool {
    limit.is_some_and(|limit| u128::from(used) * 100 >= u128::from(limit) * ATTENTION_PERCENT)
}

pub(crate) fn indicator(status: &Status, limits: &TokenLimits, used: TokenTotals) -> Indicator {
    match status {
        Status::Problem { .. } => Indicator::Problem,
        _ if near(limits.daily, used.today) || near(limits.monthly, used.this_month) => Indicator::Warning,
        Status::Ready => Indicator::Good,
        Status::Unknown | Status::Checking => Indicator::Unknown,
    }
}

/// The short state shown on a connection's row.
pub(crate) fn label(status: &Status, limits: &TokenLimits, used: TokenTotals) -> &'static str {
    match status {
        Status::Checking => "Checking connection",
        Status::Problem { kind, .. } => match kind {
            ErrorKind::Authentication => "Authentication Failed",
            ErrorKind::Unreachable => "Unreachable",
            ErrorKind::ServiceDown => "Service Down",
            ErrorKind::RateLimited => "Rate Limited",
            ErrorKind::Rejected => "Request Rejected",
            ErrorKind::Protocol => "Unexpected Answer",
            ErrorKind::ContextFull => "Context Full",
        },
        _ if limits.exhausted(used).is_some() => "Token Limit Reached",
        Status::Ready => "Ready",
        Status::Unknown => "Not Checked",
    }
}

/// A count with its digits grouped in threes.
pub(crate) fn grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

fn of(used: u64, limit: Option<u64>) -> String {
    match limit {
        Some(limit) => format!("{}/{}", grouped(used), grouped(limit)),
        None => grouped(used),
    }
}

pub(crate) fn usage_summary(limits: &TokenLimits, used: TokenTotals) -> String {
    format!("Token usage {} today, {} this month", of(used.today, limits.daily), of(used.this_month, limits.monthly))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn problems_come_before_warnings_and_warnings_before_good() {
        let limits = TokenLimits { daily: Some(100), monthly: None };
        let used = |today| TokenTotals { today, this_month: today };
        assert_eq!(indicator(&Status::Ready, &limits, used(74)), Indicator::Good);
        assert_eq!(indicator(&Status::Ready, &limits, used(75)), Indicator::Warning);
        assert_eq!(indicator(&Status::Unknown, &limits, used(0)), Indicator::Unknown);
        let down = Status::Problem { kind: ErrorKind::ServiceDown, message: String::new() };
        assert_eq!(indicator(&down, &limits, used(100)), Indicator::Problem);
        assert_eq!(label(&down, &limits, used(100)), "Service Down");
        assert_eq!(label(&Status::Ready, &limits, used(100)), "Token Limit Reached");
    }

    #[test]
    fn usage_is_written_with_its_limits() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(1_234_567), "1,234,567");
        assert_eq!(grouped(100_000), "100,000");
        let limits = TokenLimits { daily: Some(5_000), monthly: None };
        let used = TokenTotals { today: 1_200, this_month: 30_000 };
        assert_eq!(usage_summary(&limits, used), "Token usage 1,200/5,000 today, 30,000 this month");
    }
}
