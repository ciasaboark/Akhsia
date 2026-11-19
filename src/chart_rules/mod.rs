//! The rules of a chart filter: testing a value of a column with text, number, date, time, blank
//! and true or false rules, and combining the results as "all" or "any".
//!
//! The tests themselves are pure functions, one module for each kind of data: [`text`], [`number`],
//! [`date`], [`time`] and [`flags`] (blank and true or false), and [`combine`] for all or any.
//! This module only joins them to a column: [`compile`] reads the rules once for a column of a
//! result, working out what needs the whole column (the biggest ten, above the average) and which
//! day it is, and [`CompiledRules::passes`] then tests a value with nothing but the values it was
//! given.
//!
//! A rule that is not filled in yet (text with nothing to look for, a date with no day) asks
//! nothing, so a rule that is half written does not empty the chart.

pub(crate) mod catalog;
pub(crate) mod combine;
pub(crate) mod date;
pub(crate) mod flags;
pub(crate) mod number;
pub(crate) mod text;
pub(crate) mod time;

use chrono::NaiveDate;

use crate::state::{FilterRuleV1, FilterRulesV1, QueryResult};

/// Rules compiled for one column.
#[derive(Clone, Debug)]
pub(crate) struct CompiledRules {
    any: bool,
    rules: Vec<Compiled>,
}

#[derive(Clone, Debug)]
enum Compiled {
    /// A rule that asks nothing.
    Open,
    Text { op: crate::state::TextOpV1, value: String, ignore_case: bool },
    Number { rule: number::NumberRule, facts: number::ColumnFacts },
    Date(date::DateTest),
    Time(time::TimeRule),
    Blank(bool),
    Boolean(bool),
}

/// Compiles rules for a column of a result. `today` is the day relative date rules count from.
pub(crate) fn compile(rules: &FilterRulesV1, result: &QueryResult, column: usize, today: NaiveDate) -> CompiledRules {
    // The column's numbers are only gathered when a rule asks about them.
    let numbers = std::cell::OnceCell::new();
    let sorted_numbers = || {
        numbers.get_or_init(|| {
            let mut values: Vec<f64> =
                result.rows.iter().filter_map(|row| row.values.get(column).and_then(|cell| cell.text.as_deref()).and_then(number::parse)).collect();
            values.sort_by(f64::total_cmp);
            values
        })
    };
    let compiled = rules
        .rules
        .iter()
        .map(|rule| match rule {
            FilterRuleV1::Text { op, value, ignore_case } if !value.is_empty() => Compiled::Text { op: *op, value: value.clone(), ignore_case: *ignore_case },
            FilterRuleV1::Text { .. } => Compiled::Open,
            FilterRuleV1::Number { op, value, upper, low_inclusive, high_inclusive } => {
                let rule = number::NumberRule { op: *op, value: *value, upper: *upper, low_inclusive: *low_inclusive, high_inclusive: *high_inclusive };
                if number::asks(&rule) {
                    Compiled::Number { rule, facts: number::column_facts(&rule, sorted_numbers()) }
                } else {
                    Compiled::Open
                }
            }
            FilterRuleV1::Date { op, from, to, number } => match date::test_for(*op, from, to, *number, today) {
                date::DateTest::Open => Compiled::Open,
                test => Compiled::Date(test),
            },
            FilterRuleV1::Time { op, from, to } => time::compile(*op, from, to).map_or(Compiled::Open, Compiled::Time),
            FilterRuleV1::Blank { blank } => Compiled::Blank(*blank),
            FilterRuleV1::Boolean { value } => Compiled::Boolean(*value),
        })
        .collect();
    CompiledRules { any: rules.any, rules: compiled }
}

impl Compiled {
    /// What the rule says about a value: `None` when it asks nothing.
    fn outcome(&self, value: Option<&str>) -> Option<bool> {
        Some(match self {
            Compiled::Open => return None,
            Compiled::Text { op, value: wanted, ignore_case } => text::matches(*op, value, wanted, *ignore_case),
            Compiled::Number { rule, facts } => number::passes(rule, facts, value.and_then(number::parse)),
            Compiled::Date(test) => date::passes(test, value),
            Compiled::Time(rule) => time::passes(rule, value.and_then(time::seconds_of)),
            Compiled::Blank(want_blank) => flags::blank_passes(value, *want_blank),
            Compiled::Boolean(wanted) => flags::boolean_passes(value, *wanted),
        })
    }
}

impl CompiledRules {
    /// Whether a value (`None` for blank) passes: all of the rules, or with "any", at least one.
    /// No rules lets everything pass.
    pub(crate) fn passes(&self, value: Option<&str>) -> bool {
        let outcomes: Vec<Option<bool>> = self.rules.iter().map(|rule| rule.outcome(value)).collect();
        combine::combine(&outcomes, self.any)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{DateOpV1, NumberOpV1, ResultCell, ResultColumn, ResultRow, TextOpV1, TimeOpV1};

    fn result(values: &[Option<&str>]) -> QueryResult {
        let mut result = QueryResult::started(vec![ResultColumn::new("c".to_string(), None)]);
        let rows: Vec<ResultRow> =
            values.iter().map(|value| ResultRow { values: vec![value.map_or_else(ResultCell::null, |text| ResultCell::value(text.to_string()))] }).collect();
        let count = rows.len();
        result.push_chunk(rows, count);
        result
    }

    fn passing(rules: FilterRulesV1, values: &[Option<&str>], today: &str) -> Vec<String> {
        let compiled = compile(&rules, &result(values), 0, date::parse_day(today).unwrap());
        values.iter().filter(|value| compiled.passes(**value)).map(|value| value.unwrap_or("(null)").to_string()).collect()
    }

    fn text(op: TextOpV1, value: &str, ignore_case: bool) -> FilterRuleV1 {
        FilterRuleV1::Text { op, value: value.to_string(), ignore_case }
    }

    fn number(op: NumberOpV1, value: f64) -> FilterRuleV1 {
        FilterRuleV1::Number { op, value, upper: 0.0, low_inclusive: false, high_inclusive: false }
    }

    fn date_rule(op: DateOpV1, from: &str) -> FilterRuleV1 {
        FilterRuleV1::Date { op, from: from.to_string(), to: String::new(), number: 0 }
    }

    fn all(rules: Vec<FilterRuleV1>) -> FilterRulesV1 {
        FilterRulesV1 { any: false, rules }
    }

    fn any(rules: Vec<FilterRuleV1>) -> FilterRulesV1 {
        FilterRulesV1 { any: true, rules }
    }

    #[test]
    fn a_column_of_text_is_filtered_by_all_or_any_of_its_rules() {
        let values = [Some("Apple"), Some("Avocado"), Some("Banana"), Some("Cherry"), None];
        let starts_with_a = text(TextOpV1::StartsWith, "A", false);
        let ends_with_a = text(TextOpV1::EndsWith, "a", false);
        let has_an = text(TextOpV1::Contains, "an", true);
        assert_eq!(passing(all(vec![starts_with_a.clone()]), &values, "2024-01-01"), ["Apple", "Avocado"]);
        assert_eq!(passing(all(vec![starts_with_a.clone(), ends_with_a.clone()]), &values, "2024-01-01"), Vec::<String>::new(), "A AND a");
        assert_eq!(passing(any(vec![starts_with_a.clone(), ends_with_a.clone()]), &values, "2024-01-01"), ["Apple", "Avocado", "Banana"], "A OR a");
        assert_eq!(passing(all(vec![ends_with_a, has_an.clone()]), &values, "2024-01-01"), ["Banana"]);
        assert_eq!(passing(any(vec![starts_with_a, has_an]), &values, "2024-01-01"), ["Apple", "Avocado", "Banana"]);
    }

    #[test]
    fn a_column_of_numbers_works_out_the_rules_that_need_the_whole_column() {
        let values = [Some("10"), Some("20"), Some("30"), Some("30"), Some("100"), Some("x"), None];
        let pick = |rule| passing(all(vec![rule]), &values, "2024-01-01");
        assert_eq!(pick(number(NumberOpV1::Top, 2.0)), ["30", "30", "100"]);
        assert_eq!(pick(number(NumberOpV1::Bottom, 2.0)), ["10", "20"]);
        assert_eq!(pick(number(NumberOpV1::AboveAverage, 0.0)), ["100"], "the average of the numbers is 38; the text is not counted");
        assert_eq!(pick(number(NumberOpV1::BelowAverage, 0.0)), ["10", "20", "30", "30"]);
        assert_eq!(pick(number(NumberOpV1::NotEquals, 30.0)), ["10", "20", "100", "x", "(null)"]);
        assert_eq!(pick(number(NumberOpV1::Top, 0.0)).len(), 7, "the biggest none asks nothing");
    }

    #[test]
    fn number_rules_combine_into_a_range_or_a_pair_of_choices() {
        let values = [Some("1"), Some("5"), Some("10"), Some("15")];
        let over_two = FilterRuleV1::Number { op: NumberOpV1::Greater, value: 2.0, upper: 0.0, low_inclusive: false, high_inclusive: false };
        let under_ten = FilterRuleV1::Number { op: NumberOpV1::Less, value: 10.0, upper: 0.0, low_inclusive: true, high_inclusive: false };
        assert_eq!(passing(all(vec![over_two.clone(), under_ten.clone()]), &values, "2024-01-01"), ["5", "10"], "> 2 AND <= 10");
        let tiny = number(NumberOpV1::Less, 2.0);
        let huge = number(NumberOpV1::Greater, 12.0);
        assert_eq!(passing(any(vec![tiny.clone(), huge.clone()]), &values, "2024-01-01"), ["1", "15"], "< 2 OR > 12");
        assert_eq!(passing(all(vec![tiny, huge]), &values, "2024-01-01"), Vec::<String>::new(), "nothing is both");
    }

    #[test]
    fn dates_and_times_filter_by_the_day_and_the_time_of_day() {
        let values = [Some("2024-05-14 08:00:00"), Some("2024-05-15 12:30:00"), Some("2024-05-16 17:00:00"), Some("never"), None];
        let pick = |rules| passing(rules, &values, "2024-05-15");
        assert_eq!(pick(all(vec![date_rule(DateOpV1::Today, "")])), ["2024-05-15 12:30:00"]);
        assert_eq!(pick(all(vec![date_rule(DateOpV1::After, "2024-05-14")])), ["2024-05-15 12:30:00", "2024-05-16 17:00:00"]);
        let afternoon = FilterRuleV1::Time { op: TimeOpV1::Greater, from: "12:00".to_string(), to: String::new() };
        assert_eq!(pick(all(vec![afternoon.clone()])), ["2024-05-15 12:30:00", "2024-05-16 17:00:00"]);
        assert_eq!(pick(all(vec![date_rule(DateOpV1::Today, ""), afternoon.clone()])), ["2024-05-15 12:30:00"], "today AND after noon");
        assert_eq!(
            pick(any(vec![date_rule(DateOpV1::Yesterday, ""), afternoon])),
            ["2024-05-14 08:00:00", "2024-05-15 12:30:00", "2024-05-16 17:00:00"],
            "yesterday OR after noon"
        );
    }

    #[test]
    fn blank_and_true_false_rules_work_beside_the_others() {
        let values = [Some("Apple"), Some("  "), None];
        assert_eq!(passing(all(vec![FilterRuleV1::Blank { blank: true }]), &values, "2024-01-01"), ["  ", "(null)"]);
        assert_eq!(passing(all(vec![FilterRuleV1::Blank { blank: false }]), &values, "2024-01-01"), ["Apple"]);
        assert_eq!(
            passing(any(vec![FilterRuleV1::Blank { blank: true }, text(TextOpV1::StartsWith, "A", false)]), &values, "2024-01-01"),
            ["Apple", "  ", "(null)"],
            "blank OR starts with A"
        );
        let flags = [Some("true"), Some("false"), Some("1"), None];
        assert_eq!(passing(all(vec![FilterRuleV1::Boolean { value: true }]), &flags, "2024-01-01"), ["true", "1"]);
    }

    #[test]
    fn rules_of_different_kinds_may_be_mixed() {
        let values = [Some("2024-05-15"), Some("12"), Some("hello"), None];
        let rules = any(vec![date_rule(DateOpV1::Today, ""), number(NumberOpV1::Greater, 10.0), FilterRuleV1::Blank { blank: true }]);
        assert_eq!(passing(rules, &values, "2024-05-15"), ["2024-05-15", "12", "(null)"]);
    }

    #[test]
    fn an_unfinished_rule_asks_nothing_and_changes_neither_all_nor_any() {
        let values = [Some("Apple"), Some("Banana"), None];
        let unfinished = [
            text(TextOpV1::Contains, "", false),
            date_rule(DateOpV1::Equals, ""),
            number(NumberOpV1::Top, 0.0),
            FilterRuleV1::Time { op: TimeOpV1::Greater, from: String::new(), to: String::new() },
        ];
        for rule in unfinished {
            assert_eq!(passing(all(vec![rule.clone()]), &values, "2024-01-01").len(), 3, "alone it lets everything through: {rule:?}");
            assert_eq!(passing(any(vec![rule.clone()]), &values, "2024-01-01").len(), 3);
            let starts_with_a = text(TextOpV1::StartsWith, "A", false);
            assert_eq!(passing(all(vec![rule.clone(), starts_with_a.clone()]), &values, "2024-01-01"), ["Apple"], "all: {rule:?}");
            assert_eq!(passing(any(vec![rule.clone(), starts_with_a]), &values, "2024-01-01"), ["Apple"], "any: {rule:?}");
        }
        assert_eq!(passing(FilterRulesV1::default(), &values, "2024-01-01").len(), 3, "no rules asks nothing");
    }

    #[test]
    fn rules_are_saved_as_readable_json_and_old_filters_still_load() {
        let rules = any(vec![text(TextOpV1::StartsWith, "A", true), number(NumberOpV1::Top, 3.0)]);
        let json = serde_json::to_value(&rules).unwrap();
        assert_eq!(json["any"], true);
        assert_eq!(json["rules"][0]["type"], "text");
        assert_eq!(json["rules"][0]["op"], "starts_with");
        assert_eq!(json["rules"][1]["op"], "top");
        assert_eq!(serde_json::from_value::<FilterRulesV1>(json).unwrap(), rules);
        assert!(serde_json::to_value(all(vec![])).unwrap().get("any").is_none(), "all is the default and is not written");
        let plain = crate::state::ChartFilterV1 {
            column: crate::state::QueryColumnSourceV1::Field { name: "a".to_string(), source_id: None },
            mode: crate::state::FilterModeV1::Only,
            values: vec!["x".to_string()],
            rules: None,
        };
        let saved = serde_json::to_value(&plain).unwrap();
        assert!(saved.get("rules").is_none(), "a filter without rules is saved as before");
        let old: crate::state::ChartFilterV1 = serde_json::from_value(saved).expect("a filter saved before rules were added loads");
        assert!(old.rules.is_none() && !old.has_rules());
    }
}
