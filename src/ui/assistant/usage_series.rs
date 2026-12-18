//! The token usage of a connection as the lines of a chart.

use akhsia_ai::tools::UsageKind;
use chrono::{Datelike, Days, Months, NaiveDate};

use crate::application_database::assistant::DayUsage;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Range {
    CurrentWeek,
    #[default]
    CurrentMonth,
    LastThreeMonths,
    LastSixMonths,
}

impl Range {
    pub(super) const ALL: [Self; 4] = [Self::CurrentMonth, Self::CurrentWeek, Self::LastThreeMonths, Self::LastSixMonths];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::CurrentWeek => "Current week",
            Self::CurrentMonth => "Current month",
            Self::LastThreeMonths => "Last 3 months",
            Self::LastSixMonths => "Last 6 months",
        }
    }

    /// The first day shown. Weeks start on Monday.
    pub(super) fn first_day(self, today: NaiveDate) -> NaiveDate {
        let back = |days| today.checked_sub_days(Days::new(days)).unwrap_or(today);
        let months = |months| today.checked_sub_months(Months::new(months)).unwrap_or(today);
        match self {
            Self::CurrentWeek => back(u64::from(today.weekday().num_days_from_monday())),
            Self::CurrentMonth => today.with_day(1).unwrap_or(today),
            Self::LastThreeMonths => months(3),
            Self::LastSixMonths => months(6),
        }
    }
}

/// The kinds of work a line is drawn for, in the fixed order that gives each its color. Summarizing is part of
/// chatting here, which also keeps the lines to as many as there are colors for.
pub(super) const LINES: [(&str, &[UsageKind]); 8] = [
    ("Chat", &[UsageKind::Chat, UsageKind::Compaction]),
    ("Report edits", &[UsageKind::ReportEdit]),
    ("Reading", &[UsageKind::Reading]),
    ("Template edits", &[UsageKind::TemplateEdit]),
    ("Running", &[UsageKind::Running]),
    ("Connection edits", &[UsageKind::ConnectionEdit]),
    ("Schedule edits", &[UsageKind::SchedulerEdit]),
    ("Settings edits", &[UsageKind::SettingsEdit]),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub(super) name: &'static str,
    /// Which of the fixed colors it has.
    pub(super) color: usize,
    pub(super) values: Vec<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Series {
    pub(super) days: Vec<NaiveDate>,
    pub(super) lines: Vec<Line>,
    /// Whether the lines are parts of a total, drawn as areas stacked on each other.
    pub(super) stacked: bool,
}

impl Series {
    /// Every day of the range up to today, with one line for the total, or one for each kind of work that occurred.
    pub(super) fn new(usage: &[DayUsage], range: Range, today: NaiveDate, by_kind: bool) -> Self {
        let first = range.first_day(today);
        let days: Vec<NaiveDate> = first.iter_days().take_while(|day| *day <= today).collect();
        let line = |name, color, kinds: Option<&[UsageKind]>| {
            let mut values = vec![0u64; days.len()];
            for entry in usage.iter().filter(|entry| kinds.is_none_or(|kinds| kinds.contains(&entry.kind))) {
                if let Some(value) = days.iter().position(|day| *day == entry.day).and_then(|index| values.get_mut(index)) {
                    *value = value.saturating_add(entry.tokens);
                }
            }
            Line { name, color, values }
        };
        let lines = if by_kind {
            LINES
                .iter()
                .enumerate()
                .map(|(color, (name, kinds))| line(name, color, Some(kinds)))
                .filter(|line| line.values.iter().any(|value| *value > 0))
                .collect()
        } else {
            vec![line("Tokens", 0, None)]
        };
        Self { days, lines, stacked: by_kind }
    }

    /// For each line, how high it reaches on each day with the lines before it underneath.
    pub(super) fn tops(&self) -> Vec<Vec<u64>> {
        let mut below: Vec<u64> = Vec::new();
        self.lines
            .iter()
            .map(|line| {
                below.resize(line.values.len(), 0);
                for (sum, value) in below.iter_mut().zip(&line.values) {
                    *sum = sum.saturating_add(*value);
                }
                below.clone()
            })
            .collect()
    }

    /// The total of one day over all lines.
    pub(super) fn total(&self, index: usize) -> u64 {
        self.lines.iter().filter_map(|line| line.values.get(index)).fold(0, |sum, value| sum.saturating_add(*value))
    }

    /// How many equal steps the axis has below its top, so that each gridline is a round number too.
    pub(super) fn steps(&self) -> u64 {
        let mut leading = self.ceiling();
        while leading >= 10 && leading.is_multiple_of(10) {
            leading /= 10;
        }
        if matches!(leading, 1 | 5) { 5 } else { 4 }
    }

    /// The top of the chart: a round number at or above the largest total of a day.
    pub(super) fn ceiling(&self) -> u64 {
        let largest = self.tops().last().and_then(|totals| totals.iter().copied().max()).unwrap_or(0).max(4);
        let magnitude = 10u64.pow(largest.ilog10());
        [1, 2, 4, 5, 8, 10].iter().map(|step| step * magnitude).find(|ceiling| *ceiling >= largest).unwrap_or(largest)
    }
}

/// A count short enough for an axis.
pub(super) fn short(value: u64) -> String {
    let scaled = |unit: u64, suffix: &str| {
        let tenths = value / (unit / 10);
        if tenths.is_multiple_of(10) { format!("{}{suffix}", tenths / 10) } else { format!("{}.{}{suffix}", tenths / 10, tenths % 10) }
    };
    match value {
        0..1_000 => value.to_string(),
        1_000..1_000_000 => scaled(1_000, "k"),
        _ => scaled(1_000_000, "M"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, month, day).unwrap()
    }

    #[test]
    fn days_without_usage_are_zero_and_only_used_kinds_get_lines() {
        let usage = [
            DayUsage { day: day(11, 30), kind: UsageKind::Chat, tokens: 9 },
            DayUsage { day: day(12, 1), kind: UsageKind::Chat, tokens: 10 },
            DayUsage { day: day(12, 1), kind: UsageKind::Compaction, tokens: 5 },
            DayUsage { day: day(12, 3), kind: UsageKind::ReportEdit, tokens: 7 },
        ];
        let total = Series::new(&usage, Range::CurrentMonth, day(12, 3), false);
        assert_eq!(total.days.len(), 3);
        assert_eq!(total.lines[0].values, vec![15, 0, 7]);
        let kinds = Series::new(&usage, Range::CurrentMonth, day(12, 3), true);
        assert_eq!(kinds.lines.iter().map(|line| line.name).collect::<Vec<_>>(), ["Chat", "Report edits"]);
        // 3 December 2026 is a Thursday.
        assert_eq!(Series::new(&usage, Range::CurrentWeek, day(12, 3), false).days.first(), Some(&day(11, 30)));
    }

    #[test]
    fn kinds_of_work_stack_up_to_the_total() {
        let usage = [
            DayUsage { day: day(12, 1), kind: UsageKind::Chat, tokens: 300 },
            DayUsage { day: day(12, 1), kind: UsageKind::Reading, tokens: 400 },
            DayUsage { day: day(12, 2), kind: UsageKind::Reading, tokens: 100 },
        ];
        let kinds = Series::new(&usage, Range::CurrentMonth, day(12, 2), true);
        assert_eq!(kinds.tops(), [vec![300, 0], vec![700, 100]]);
        let total = Series::new(&usage, Range::CurrentMonth, day(12, 2), false);
        assert_eq!((kinds.total(0), kinds.ceiling()), (total.lines[0].values[0], total.ceiling()));
        assert_eq!(kinds.ceiling(), 800);
    }

    #[test]
    fn the_axis_uses_round_numbers() {
        let with = |value| Series { days: Vec::new(), lines: vec![Line { name: "", color: 0, values: vec![value] }], stacked: false };
        assert_eq!(with(0).ceiling(), 4);
        assert_eq!(with(4_300).ceiling(), 5_000);
        assert_eq!(with(100_000).ceiling(), 100_000);
        assert_eq!((with(4_300).steps(), with(100_000).steps(), with(7_000).steps()), (5, 5, 4));
        assert_eq!(short(5_000), "5k");
        assert_eq!(short(2_500_000), "2.5M");
        assert_eq!(short(750), "750");
    }
}
