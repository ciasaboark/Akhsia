//! What rules a column can be given, for the dialog that edits them: the kind of rule a column
//! takes, the choices of "what to ask" for each kind, and how a choice makes a rule or changes one.
//! Pure, so the dialog only has to show it.

use crate::formatting::DataKind;
use crate::state::{DateOpV1, FilterRuleV1, NumberOpV1, TextOpV1, TimeOpV1};

/// The kind of rules a column takes, which follows the kind of data it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RuleKind {
    Text,
    Number,
    Date,
    Time,
    Boolean,
}

/// One thing a rule can ask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Operator {
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
}

const fn op(id: &'static str, label: &'static str) -> Operator {
    Operator { id, label }
}

const BLANKS: [Operator; 2] = [op("blank", "is blank"), op("not_blank", "is not blank")];

const TEXT: &[Operator] = &[
    op("text.equals", "equals"),
    op("text.not_equals", "does not equal"),
    op("text.contains", "contains"),
    op("text.not_contains", "does not contain"),
    op("text.starts_with", "starts with"),
    op("text.ends_with", "ends with"),
    BLANKS[0],
    BLANKS[1],
];

const NUMBER: &[Operator] = &[
    op("number.equals", "equals"),
    op("number.not_equals", "does not equal"),
    op("number.greater", "is greater than"),
    op("number.less", "is less than"),
    op("number.between", "is between"),
    op("number.top", "is in the top"),
    op("number.bottom", "is in the bottom"),
    op("number.above_average", "is above average"),
    op("number.below_average", "is below average"),
    BLANKS[0],
    BLANKS[1],
];

const DATE: &[Operator] = &[
    op("date.equals", "is"),
    op("date.before", "is before"),
    op("date.after", "is after"),
    op("date.between", "is between"),
    op("date.yesterday", "is yesterday"),
    op("date.today", "is today"),
    op("date.tomorrow", "is tomorrow"),
    op("date.last_week", "is last week"),
    op("date.this_week", "is this week"),
    op("date.next_week", "is next week"),
    op("date.last_month", "is last month"),
    op("date.this_month", "is this month"),
    op("date.next_month", "is next month"),
    op("date.last_quarter", "is last quarter"),
    op("date.this_quarter", "is this quarter"),
    op("date.next_quarter", "is next quarter"),
    op("date.last_year", "is last year"),
    op("date.this_year", "is this year"),
    op("date.next_year", "is next year"),
    op("date.year_to_date", "is year to date"),
    op("date.day_of_week", "falls on the day of the week"),
    op("date.month", "falls in the month"),
    op("date.day_of_month", "falls on the day of the month"),
    BLANKS[0],
    BLANKS[1],
];

const TIME: &[Operator] = &[
    op("time.equals", "is"),
    op("time.not_equals", "is not"),
    op("time.greater", "is after"),
    op("time.less", "is before"),
    op("time.between", "is between"),
    BLANKS[0],
    BLANKS[1],
];

const BOOLEAN: &[Operator] = &[op("boolean.true", "is true"), op("boolean.false", "is false"), BLANKS[0], BLANKS[1]];

/// Returns the kind of rules a column takes: what the database says its data is, or, when it does
/// not say, what its values look like.
pub(crate) fn kind_of<'a>(data_kind: DataKind, samples: impl Iterator<Item = &'a str>) -> RuleKind {
    let data_kind = if data_kind == DataKind::Unknown { crate::formatting::infer::infer_kind(samples) } else { data_kind };
    match data_kind {
        DataKind::Number => RuleKind::Number,
        DataKind::Date | DataKind::DateTime => RuleKind::Date,
        DataKind::Time => RuleKind::Time,
        DataKind::Boolean => RuleKind::Boolean,
        DataKind::Text | DataKind::Duration | DataKind::Unknown => RuleKind::Text,
    }
}

/// Returns what a column of a kind can be asked, in the order they are offered.
pub(crate) fn operators(kind: RuleKind) -> &'static [Operator] {
    match kind {
        RuleKind::Text => TEXT,
        RuleKind::Number => NUMBER,
        RuleKind::Date => DATE,
        RuleKind::Time => TIME,
        RuleKind::Boolean => BOOLEAN,
    }
}

/// Returns the id of what a rule asks.
pub(crate) fn operator_id(rule: &FilterRuleV1) -> &'static str {
    match rule {
        FilterRuleV1::Blank { blank: true } => "blank",
        FilterRuleV1::Blank { blank: false } => "not_blank",
        FilterRuleV1::Boolean { value: true } => "boolean.true",
        FilterRuleV1::Boolean { value: false } => "boolean.false",
        FilterRuleV1::Text { op, .. } => match op {
            TextOpV1::Equals => "text.equals",
            TextOpV1::NotEquals => "text.not_equals",
            TextOpV1::Contains => "text.contains",
            TextOpV1::NotContains => "text.not_contains",
            TextOpV1::StartsWith => "text.starts_with",
            TextOpV1::EndsWith => "text.ends_with",
        },
        FilterRuleV1::Number { op, .. } => match op {
            NumberOpV1::Equals => "number.equals",
            NumberOpV1::NotEquals => "number.not_equals",
            NumberOpV1::Greater => "number.greater",
            NumberOpV1::Less => "number.less",
            NumberOpV1::Between => "number.between",
            NumberOpV1::Top => "number.top",
            NumberOpV1::Bottom => "number.bottom",
            NumberOpV1::AboveAverage => "number.above_average",
            NumberOpV1::BelowAverage => "number.below_average",
        },
        FilterRuleV1::Date { op, .. } => match op {
            DateOpV1::Equals => "date.equals",
            DateOpV1::Before => "date.before",
            DateOpV1::After => "date.after",
            DateOpV1::Between => "date.between",
            DateOpV1::Yesterday => "date.yesterday",
            DateOpV1::Today => "date.today",
            DateOpV1::Tomorrow => "date.tomorrow",
            DateOpV1::LastWeek => "date.last_week",
            DateOpV1::ThisWeek => "date.this_week",
            DateOpV1::NextWeek => "date.next_week",
            DateOpV1::LastMonth => "date.last_month",
            DateOpV1::ThisMonth => "date.this_month",
            DateOpV1::NextMonth => "date.next_month",
            DateOpV1::LastQuarter => "date.last_quarter",
            DateOpV1::ThisQuarter => "date.this_quarter",
            DateOpV1::NextQuarter => "date.next_quarter",
            DateOpV1::LastYear => "date.last_year",
            DateOpV1::ThisYear => "date.this_year",
            DateOpV1::NextYear => "date.next_year",
            DateOpV1::YearToDate => "date.year_to_date",
            DateOpV1::DayOfWeek => "date.day_of_week",
            DateOpV1::Month => "date.month",
            DateOpV1::DayOfMonth => "date.day_of_month",
        },
        FilterRuleV1::Time { op, .. } => match op {
            TimeOpV1::Equals => "time.equals",
            TimeOpV1::NotEquals => "time.not_equals",
            TimeOpV1::Greater => "time.greater",
            TimeOpV1::Less => "time.less",
            TimeOpV1::Between => "time.between",
        },
    }
}

/// Makes the rule for an id, with nothing filled in. An id that is not known gives `None`.
fn blank_rule(id: &str) -> Option<FilterRuleV1> {
    let number = |op| FilterRuleV1::Number { op, value: 0.0, upper: 0.0, low_inclusive: false, high_inclusive: false };
    let text = |op| FilterRuleV1::Text { op, value: String::new(), ignore_case: true };
    let date = |op, number| FilterRuleV1::Date { op, from: String::new(), to: String::new(), number };
    let time = |op| FilterRuleV1::Time { op, from: String::new(), to: String::new() };
    Some(match id {
        "blank" => FilterRuleV1::Blank { blank: true },
        "not_blank" => FilterRuleV1::Blank { blank: false },
        "boolean.true" => FilterRuleV1::Boolean { value: true },
        "boolean.false" => FilterRuleV1::Boolean { value: false },
        "text.equals" => text(TextOpV1::Equals),
        "text.not_equals" => text(TextOpV1::NotEquals),
        "text.contains" => text(TextOpV1::Contains),
        "text.not_contains" => text(TextOpV1::NotContains),
        "text.starts_with" => text(TextOpV1::StartsWith),
        "text.ends_with" => text(TextOpV1::EndsWith),
        "number.equals" => number(NumberOpV1::Equals),
        "number.not_equals" => number(NumberOpV1::NotEquals),
        "number.greater" => number(NumberOpV1::Greater),
        "number.less" => number(NumberOpV1::Less),
        "number.between" => FilterRuleV1::Number { op: NumberOpV1::Between, value: 0.0, upper: 0.0, low_inclusive: true, high_inclusive: true },
        "number.top" => FilterRuleV1::Number { op: NumberOpV1::Top, value: 10.0, upper: 0.0, low_inclusive: false, high_inclusive: false },
        "number.bottom" => FilterRuleV1::Number { op: NumberOpV1::Bottom, value: 10.0, upper: 0.0, low_inclusive: false, high_inclusive: false },
        "number.above_average" => number(NumberOpV1::AboveAverage),
        "number.below_average" => number(NumberOpV1::BelowAverage),
        "date.equals" => date(DateOpV1::Equals, 0),
        "date.before" => date(DateOpV1::Before, 0),
        "date.after" => date(DateOpV1::After, 0),
        "date.between" => date(DateOpV1::Between, 0),
        "date.yesterday" => date(DateOpV1::Yesterday, 0),
        "date.today" => date(DateOpV1::Today, 0),
        "date.tomorrow" => date(DateOpV1::Tomorrow, 0),
        "date.last_week" => date(DateOpV1::LastWeek, 0),
        "date.this_week" => date(DateOpV1::ThisWeek, 0),
        "date.next_week" => date(DateOpV1::NextWeek, 0),
        "date.last_month" => date(DateOpV1::LastMonth, 0),
        "date.this_month" => date(DateOpV1::ThisMonth, 0),
        "date.next_month" => date(DateOpV1::NextMonth, 0),
        "date.last_quarter" => date(DateOpV1::LastQuarter, 0),
        "date.this_quarter" => date(DateOpV1::ThisQuarter, 0),
        "date.next_quarter" => date(DateOpV1::NextQuarter, 0),
        "date.last_year" => date(DateOpV1::LastYear, 0),
        "date.this_year" => date(DateOpV1::ThisYear, 0),
        "date.next_year" => date(DateOpV1::NextYear, 0),
        "date.year_to_date" => date(DateOpV1::YearToDate, 0),
        "date.day_of_week" => date(DateOpV1::DayOfWeek, 1),
        "date.month" => date(DateOpV1::Month, 1),
        "date.day_of_month" => date(DateOpV1::DayOfMonth, 1),
        "time.equals" => time(TimeOpV1::Equals),
        "time.not_equals" => time(TimeOpV1::NotEquals),
        "time.greater" => time(TimeOpV1::Greater),
        "time.less" => time(TimeOpV1::Less),
        "time.between" => time(TimeOpV1::Between),
        _ => return None,
    })
}

/// Makes the rule for a new first choice of a kind: the first thing that kind can be asked.
pub(crate) fn first_rule(kind: RuleKind) -> FilterRuleV1 {
    blank_rule(operators(kind)[0].id).expect("every listed operator makes a rule")
}

/// Changes what a rule asks, keeping what was typed into it when the new choice is the same kind of
/// rule, so changing "starts with" to "contains" keeps the text. An id that is not known leaves the
/// rule as it is.
pub(crate) fn change_operator(previous: &FilterRuleV1, id: &str) -> FilterRuleV1 {
    let Some(mut rule) = blank_rule(id) else {
        return previous.clone();
    };
    match (&mut rule, previous) {
        (FilterRuleV1::Text { value, ignore_case, .. }, FilterRuleV1::Text { value: old, ignore_case: old_case, .. }) => {
            value.clone_from(old);
            *ignore_case = *old_case;
        }
        (
            FilterRuleV1::Number { op, value, upper, low_inclusive, high_inclusive },
            FilterRuleV1::Number { value: old, upper: old_upper, low_inclusive: old_low, high_inclusive: old_high, op: old_op },
        ) => {
            // How many a top or bottom takes is not a number to compare with, so it is not carried over.
            let counts = |op: &NumberOpV1| matches!(op, NumberOpV1::Top | NumberOpV1::Bottom);
            if counts(op) == counts(old_op) {
                *value = *old;
            }
            *upper = *old_upper;
            *low_inclusive = *old_low;
            *high_inclusive = *old_high;
        }
        (FilterRuleV1::Date { from, to, number, op }, FilterRuleV1::Date { from: old_from, to: old_to, number: old_number, op: old_op }) => {
            from.clone_from(old_from);
            to.clone_from(old_to);
            // The number is a day of the week, a month or a day of the month, which are not alike.
            if op == old_op {
                *number = *old_number;
            }
        }
        (FilterRuleV1::Time { from, to, .. }, FilterRuleV1::Time { from: old_from, to: old_to, .. }) => {
            from.clone_from(old_from);
            to.clone_from(old_to);
        }
        _ => {}
    }
    rule
}

/// Describes a rule in a few words, for a tooltip or a summary.
pub(crate) fn describe(rule: &FilterRuleV1) -> String {
    let label = operators_all().find(|operator| operator.id == operator_id(rule)).map_or("", |operator| operator.label);
    let number = |value: f64| if value.fract() == 0.0 && value.abs() < 1e15 { format!("{}", value as i64) } else { format!("{value}") };
    match rule {
        FilterRuleV1::Text { value, ignore_case, .. } => {
            if value.is_empty() {
                format!("{label} …")
            } else {
                format!("{label} \u{201c}{value}\u{201d}{}", if *ignore_case { "" } else { " (match case)" })
            }
        }
        FilterRuleV1::Number { op, value, upper, low_inclusive, high_inclusive } => match op {
            NumberOpV1::Greater => format!("{} {}", if *low_inclusive { "is at least" } else { label }, number(*value)),
            NumberOpV1::Less => format!("{} {}", if *low_inclusive { "is at most" } else { label }, number(*value)),
            NumberOpV1::Between => {
                let (low, high) = (value.min(*upper), value.max(*upper));
                format!("{label} {}{} and {}{}", number(low), if *low_inclusive { "" } else { " (not included)" }, number(high), if *high_inclusive { "" } else { " (not included)" })
            }
            NumberOpV1::Top | NumberOpV1::Bottom => format!("{label} {}", number(*value)),
            NumberOpV1::Equals | NumberOpV1::NotEquals => format!("{label} {}", number(*value)),
            NumberOpV1::AboveAverage | NumberOpV1::BelowAverage => label.to_string(),
        },
        FilterRuleV1::Date { op, from, to, number } => match op {
            DateOpV1::Equals | DateOpV1::Before | DateOpV1::After => format!("{label} {}", if from.is_empty() { "…" } else { from }),
            DateOpV1::Between => format!("{label} {} and {}", if from.is_empty() { "…" } else { from }, if to.is_empty() { "…" } else { to }),
            DateOpV1::DayOfWeek => format!("{label} {}", WEEKDAYS.get((*number as usize).wrapping_sub(1)).copied().unwrap_or("…")),
            DateOpV1::Month => format!("{label} {}", MONTHS.get((*number as usize).wrapping_sub(1)).copied().unwrap_or("…")),
            DateOpV1::DayOfMonth => format!("{label} {number}"),
            _ => label.to_string(),
        },
        FilterRuleV1::Time { op, from, to } => match op {
            TimeOpV1::Between => format!("{label} {} and {}", if from.is_empty() { "…" } else { from }, if to.is_empty() { "…" } else { to }),
            _ => format!("{label} {}", if from.is_empty() { "…" } else { from }),
        },
        FilterRuleV1::Blank { .. } | FilterRuleV1::Boolean { .. } => label.to_string(),
    }
}

/// The days of the week, Monday first, as a rule's number counts them.
pub(crate) const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
/// The months, as a rule's number counts them.
pub(crate) const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

fn operators_all() -> impl Iterator<Item = &'static Operator> {
    [TEXT, NUMBER, DATE, TIME, BOOLEAN].into_iter().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_choice_makes_a_rule_that_names_the_same_choice() {
        for kind in [RuleKind::Text, RuleKind::Number, RuleKind::Date, RuleKind::Time, RuleKind::Boolean] {
            assert!(!operators(kind).is_empty());
            for operator in operators(kind) {
                let rule = blank_rule(operator.id).unwrap_or_else(|| panic!("{} makes no rule", operator.id));
                assert_eq!(operator_id(&rule), operator.id);
            }
        }
        let mut ids: Vec<&str> = operators_all().map(|operator| operator.id).filter(|id| !id.ends_with("blank")).collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count, "an id is used twice");
    }

    #[test]
    fn a_kind_offers_what_the_request_lists() {
        let ids = |kind| operators(kind).iter().map(|operator| operator.id).collect::<Vec<_>>();
        assert_eq!(&ids(RuleKind::Text)[..6], ["text.equals", "text.not_equals", "text.contains", "text.not_contains", "text.starts_with", "text.ends_with"]);
        for needed in ["number.equals", "number.not_equals", "number.greater", "number.less", "number.between", "number.top", "number.above_average", "number.below_average"] {
            assert!(ids(RuleKind::Number).contains(&needed), "{needed}");
        }
        for needed in [
            "date.equals", "date.before", "date.after", "date.between", "date.tomorrow", "date.today", "date.yesterday", "date.next_week", "date.this_week", "date.last_week",
            "date.next_month", "date.this_month", "date.last_month", "date.this_quarter", "date.next_quarter", "date.last_quarter", "date.next_year", "date.this_year", "date.last_year",
            "date.year_to_date", "date.day_of_week", "date.month", "date.day_of_month",
        ] {
            assert!(ids(RuleKind::Date).contains(&needed), "{needed}");
        }
        for needed in ["time.equals", "time.not_equals", "time.greater", "time.less", "time.between"] {
            assert!(ids(RuleKind::Time).contains(&needed), "{needed}");
        }
        for kind in [RuleKind::Text, RuleKind::Number, RuleKind::Date, RuleKind::Time, RuleKind::Boolean] {
            assert!(ids(kind).contains(&"blank") && ids(kind).contains(&"not_blank"), "{kind:?} can ask for blanks");
        }
    }

    #[test]
    fn the_kind_follows_the_data_and_unknown_data_is_read_from_its_values() {
        let kind = |data, samples: &[&str]| kind_of(data, samples.iter().copied());
        assert_eq!(kind(DataKind::Number, &[]), RuleKind::Number);
        assert_eq!(kind(DataKind::Date, &[]), RuleKind::Date);
        assert_eq!(kind(DataKind::DateTime, &[]), RuleKind::Date);
        assert_eq!(kind(DataKind::Time, &[]), RuleKind::Time);
        assert_eq!(kind(DataKind::Boolean, &[]), RuleKind::Boolean);
        assert_eq!(kind(DataKind::Text, &["1", "2"]), RuleKind::Text, "what the database says wins");
        assert_eq!(kind(DataKind::Unknown, &["1", "2.5"]), RuleKind::Number);
        assert_eq!(kind(DataKind::Unknown, &["2024-01-01", "2024-02-01"]), RuleKind::Date);
        assert_eq!(kind(DataKind::Unknown, &["red", "blue"]), RuleKind::Text);
    }

    #[test]
    fn changing_what_a_rule_asks_keeps_what_was_typed_when_it_still_fits() {
        let text = FilterRuleV1::Text { op: TextOpV1::StartsWith, value: "ab".to_string(), ignore_case: false };
        assert_eq!(change_operator(&text, "text.contains"), FilterRuleV1::Text { op: TextOpV1::Contains, value: "ab".to_string(), ignore_case: false });
        assert_eq!(operator_id(&change_operator(&text, "blank")), "blank");
        let between = FilterRuleV1::Number { op: NumberOpV1::Between, value: 1.0, upper: 9.0, low_inclusive: false, high_inclusive: true };
        let greater = change_operator(&between, "number.greater");
        assert_eq!(greater, FilterRuleV1::Number { op: NumberOpV1::Greater, value: 1.0, upper: 9.0, low_inclusive: false, high_inclusive: true });
        let top = FilterRuleV1::Number { op: NumberOpV1::Top, value: 3.0, upper: 0.0, low_inclusive: false, high_inclusive: false };
        match change_operator(&top, "number.greater") {
            FilterRuleV1::Number { value, .. } => assert_eq!(value, 0.0, "how many is not a number to compare with"),
            other => panic!("{other:?}"),
        }
        let dow = FilterRuleV1::Date { op: DateOpV1::DayOfWeek, from: String::new(), to: String::new(), number: 5 };
        match change_operator(&dow, "date.month") {
            FilterRuleV1::Date { number, .. } => assert_eq!(number, 1, "a weekday is not a month"),
            other => panic!("{other:?}"),
        }
        let after = FilterRuleV1::Date { op: DateOpV1::After, from: "2024-05-01".to_string(), to: String::new(), number: 0 };
        match change_operator(&after, "date.before") {
            FilterRuleV1::Date { from, .. } => assert_eq!(from, "2024-05-01"),
            other => panic!("{other:?}"),
        }
        assert_eq!(change_operator(&text, "nonsense"), text, "an unknown choice changes nothing");
        assert_eq!(operator_id(&change_operator(&text, "text.equals")), "text.equals");
    }

    #[test]
    fn a_new_rule_is_the_first_choice_and_asks_nothing_until_it_is_filled_in() {
        assert_eq!(operator_id(&first_rule(RuleKind::Text)), "text.equals");
        assert_eq!(operator_id(&first_rule(RuleKind::Boolean)), "boolean.true");
        assert!(matches!(first_rule(RuleKind::Text), FilterRuleV1::Text { ignore_case: true, .. }), "ignoring case is the usual wish");
    }

    #[test]
    fn rules_are_described_in_a_few_words() {
        let text = |op, value: &str, ignore_case| FilterRuleV1::Text { op, value: value.to_string(), ignore_case };
        assert_eq!(describe(&text(TextOpV1::StartsWith, "A", true)), "starts with \u{201c}A\u{201d}");
        assert_eq!(describe(&text(TextOpV1::Contains, "x", false)), "contains \u{201c}x\u{201d} (match case)");
        assert_eq!(describe(&text(TextOpV1::Contains, "", true)), "contains …");
        let number = |op, value, upper, low, high| FilterRuleV1::Number { op, value, upper, low_inclusive: low, high_inclusive: high };
        assert_eq!(describe(&number(NumberOpV1::Greater, 5.0, 0.0, false, false)), "is greater than 5");
        assert_eq!(describe(&number(NumberOpV1::Greater, 5.0, 0.0, true, false)), "is at least 5");
        assert_eq!(describe(&number(NumberOpV1::Less, 2.5, 0.0, true, false)), "is at most 2.5");
        assert_eq!(describe(&number(NumberOpV1::Between, 1.0, 10.0, true, true)), "is between 1 and 10");
        assert_eq!(describe(&number(NumberOpV1::Top, 3.0, 0.0, false, false)), "is in the top 3");
        assert_eq!(describe(&number(NumberOpV1::AboveAverage, 0.0, 0.0, false, false)), "is above average");
        let date = |op, from: &str, to: &str, number| FilterRuleV1::Date { op, from: from.to_string(), to: to.to_string(), number };
        assert_eq!(describe(&date(DateOpV1::Before, "2024-05-01", "", 0)), "is before 2024-05-01");
        assert_eq!(describe(&date(DateOpV1::Between, "2024-05-01", "", 0)), "is between 2024-05-01 and …");
        assert_eq!(describe(&date(DateOpV1::DayOfWeek, "", "", 3)), "falls on the day of the week Wednesday");
        assert_eq!(describe(&date(DateOpV1::Month, "", "", 12)), "falls in the month December");
        assert_eq!(describe(&date(DateOpV1::ThisWeek, "", "", 0)), "is this week");
        assert_eq!(describe(&FilterRuleV1::Time { op: TimeOpV1::Between, from: "09:00".to_string(), to: "17:00".to_string() }), "is between 09:00 and 17:00");
        assert_eq!(describe(&FilterRuleV1::Blank { blank: false }), "is not blank");
        assert_eq!(describe(&FilterRuleV1::Boolean { value: true }), "is true");
    }
}
