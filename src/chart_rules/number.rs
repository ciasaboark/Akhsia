//! Rules on numbers. Pure: numbers in, a yes or no out. What a rule asks of the whole column (the
//! biggest ten, above the average) is worked out from the column's sorted numbers by
//! [`column_facts`], so testing a value afterwards needs nothing but those facts.

use crate::state::NumberOpV1;

/// What a rule on numbers is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NumberRule {
    pub(crate) op: NumberOpV1,
    /// What is compared with, the lower end of a range, or how many for top and bottom.
    pub(crate) value: f64,
    /// The upper end of a range.
    pub(crate) upper: f64,
    /// Whether a value equal to `value` passes a greater or less than rule, or the lower end of a range.
    pub(crate) low_inclusive: bool,
    /// Whether a value equal to `upper` passes a range.
    pub(crate) high_inclusive: bool,
}

/// What a rule needs to know about the whole column.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ColumnFacts {
    /// The average of the column's numbers; 0 when it has none.
    pub(crate) average: f64,
    /// For a top or bottom rule: the number a value has to reach (or not pass) to be one of them.
    pub(crate) cutoff: Option<f64>,
}

/// Parses text as a number the way a cell holds it: plain digits with an optional sign, decimal
/// point and exponent, and nothing else.
pub(crate) fn parse(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|number| number.is_finite())
}

/// Whether two numbers are the same, allowing for the error of adding and dividing.
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

/// Works out what a rule needs from a column's numbers, given in ascending order.
pub(crate) fn column_facts(rule: &NumberRule, sorted: &[f64]) -> ColumnFacts {
    let average = if sorted.is_empty() { 0.0 } else { sorted.iter().sum::<f64>() / sorted.len() as f64 };
    let count = rule.value.max(0.0).floor() as usize;
    // Asking for more than there are takes them all, and asking for none takes none.
    let cutoff = match rule.op {
        NumberOpV1::Top if count > 0 => sorted.get(sorted.len().saturating_sub(count)).copied(),
        NumberOpV1::Bottom if count > 0 => sorted.get((count - 1).min(sorted.len().saturating_sub(1))).copied(),
        _ => None,
    };
    ColumnFacts { average, cutoff }
}

/// Whether a rule asks anything. The biggest or smallest none does not: it is a rule not filled in.
pub(crate) fn asks(rule: &NumberRule) -> bool {
    !matches!(rule.op, NumberOpV1::Top | NumberOpV1::Bottom) || rule.value >= 1.0
}

/// Whether a value passes. A value that is not a number (`None`) passes "does not equal" and
/// nothing else.
pub(crate) fn passes(rule: &NumberRule, facts: &ColumnFacts, value: Option<f64>) -> bool {
    let Some(number) = value else {
        return rule.op == NumberOpV1::NotEquals;
    };
    match rule.op {
        NumberOpV1::Equals => same(number, rule.value),
        NumberOpV1::NotEquals => !same(number, rule.value),
        NumberOpV1::Greater => number > rule.value || (rule.low_inclusive && same(number, rule.value)),
        NumberOpV1::Less => number < rule.value || (rule.low_inclusive && same(number, rule.value)),
        NumberOpV1::Between => {
            let (low, high) = (rule.value.min(rule.upper), rule.value.max(rule.upper));
            (number > low || (rule.low_inclusive && same(number, low))) && (number < high || (rule.high_inclusive && same(number, high)))
        }
        NumberOpV1::Top => facts.cutoff.is_some_and(|cutoff| number >= cutoff),
        NumberOpV1::Bottom => facts.cutoff.is_some_and(|cutoff| number <= cutoff),
        NumberOpV1::AboveAverage => number > facts.average,
        NumberOpV1::BelowAverage => number < facts.average,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use NumberOpV1::*;

    fn rule(op: NumberOpV1, value: f64) -> NumberRule {
        NumberRule { op, value, upper: 0.0, low_inclusive: false, high_inclusive: false }
    }

    fn range(low: f64, high: f64, low_inclusive: bool, high_inclusive: bool) -> NumberRule {
        NumberRule { op: Between, value: low, upper: high, low_inclusive, high_inclusive }
    }

    fn check(rule: &NumberRule, sorted: &[f64], value: f64) -> bool {
        passes(rule, &column_facts(rule, sorted), Some(value))
    }

    #[test]
    fn numbers_are_read_plainly() {
        assert_eq!(parse("12"), Some(12.0));
        assert_eq!(parse(" -3.5 "), Some(-3.5));
        assert_eq!(parse("1e3"), Some(1000.0));
        assert_eq!(parse(""), None);
        assert_eq!(parse("12abc"), None);
        assert_eq!(parse("1,000"), None, "a thousands separator is not part of a stored number");
        assert_eq!(parse("NaN"), None);
        assert_eq!(parse("inf"), None);
    }

    #[test]
    fn equals_and_does_not_equal_forgive_the_error_of_arithmetic() {
        assert!(check(&rule(Equals, 5.0), &[], 5.0));
        assert!(!check(&rule(Equals, 5.0), &[], 5.1));
        assert!(check(&rule(Equals, 0.3), &[], 0.1 + 0.2));
        assert!(!check(&rule(NotEquals, 0.3), &[], 0.1 + 0.2));
        assert!(check(&rule(NotEquals, 5.0), &[], 6.0));
        assert!(check(&rule(Equals, 0.0), &[], -0.0));
    }

    #[test]
    fn greater_and_less_than_are_strict_unless_equal_is_allowed() {
        let greater = rule(Greater, 5.0);
        assert!(check(&greater, &[], 5.5) && !check(&greater, &[], 5.0) && !check(&greater, &[], 4.0));
        let greater_or_equal = NumberRule { low_inclusive: true, ..greater };
        assert!(check(&greater_or_equal, &[], 5.0) && check(&greater_or_equal, &[], 6.0) && !check(&greater_or_equal, &[], 4.9));
        let less = rule(Less, 5.0);
        assert!(check(&less, &[], 4.0) && !check(&less, &[], 5.0) && !check(&less, &[], 6.0));
        let less_or_equal = NumberRule { low_inclusive: true, ..less };
        assert!(check(&less_or_equal, &[], 5.0) && check(&less_or_equal, &[], 4.0) && !check(&less_or_equal, &[], 5.1));
        assert!(check(&greater, &[], -1.0 + 7.0) && !check(&greater, &[], -10.0), "negative numbers compare as they should");
    }

    #[test]
    fn between_may_include_either_end_and_the_ends_may_be_given_either_way_round() {
        let neither = range(1.0, 10.0, false, false);
        assert!(check(&neither, &[], 5.0) && !check(&neither, &[], 1.0) && !check(&neither, &[], 10.0));
        let low = range(1.0, 10.0, true, false);
        assert!(check(&low, &[], 1.0) && !check(&low, &[], 10.0));
        let high = range(1.0, 10.0, false, true);
        assert!(!check(&high, &[], 1.0) && check(&high, &[], 10.0));
        let both = range(1.0, 10.0, true, true);
        assert!(check(&both, &[], 1.0) && check(&both, &[], 10.0) && !check(&both, &[], 10.5) && !check(&both, &[], 0.5));
        // The flags belong to the lower and the upper end, not to the order the ends were typed in.
        let backwards = range(10.0, 1.0, true, false);
        assert!(check(&backwards, &[], 1.0) && !check(&backwards, &[], 10.0));
        let point = range(3.0, 3.0, true, true);
        assert!(check(&point, &[], 3.0) && !check(&point, &[], 3.1), "a range of one number");
    }

    #[test]
    fn the_biggest_and_smallest_take_every_tie_with_the_last_one() {
        let sorted = [10.0, 20.0, 30.0, 30.0, 100.0];
        let top2 = rule(Top, 2.0);
        assert_eq!(column_facts(&top2, &sorted).cutoff, Some(30.0));
        assert!(check(&top2, &sorted, 100.0) && check(&top2, &sorted, 30.0) && !check(&top2, &sorted, 20.0));
        let top1 = rule(Top, 1.0);
        assert!(check(&top1, &sorted, 100.0) && !check(&top1, &sorted, 30.0));
        let bottom2 = rule(Bottom, 2.0);
        assert_eq!(column_facts(&bottom2, &sorted).cutoff, Some(20.0));
        assert!(check(&bottom2, &sorted, 10.0) && check(&bottom2, &sorted, 20.0) && !check(&bottom2, &sorted, 30.0));
        let bottom3 = rule(Bottom, 3.0);
        assert!(check(&bottom3, &sorted, 30.0), "both 30s tie for third");
    }

    #[test]
    fn asking_for_more_than_there_are_takes_all_and_asking_for_none_asks_nothing() {
        let sorted = [1.0, 2.0, 3.0];
        for op in [Top, Bottom] {
            let all = rule(op, 50.0);
            assert!([1.0, 2.0, 3.0].iter().all(|value| check(&all, &sorted, *value)), "{op:?}");
            let none = rule(op, 0.0);
            assert!(!asks(&none), "{op:?}");
            assert_eq!(column_facts(&none, &sorted).cutoff, None);
            let fractional = rule(op, 1.9);
            assert_eq!(column_facts(&fractional, &sorted).cutoff, column_facts(&rule(op, 1.0), &sorted).cutoff, "a part of a row is none of one");
            assert!(!asks(&rule(op, -4.0)));
        }
        assert!(asks(&rule(Top, 1.0)) && asks(&rule(Equals, 0.0)) && asks(&rule(AboveAverage, 0.0)));
        assert!(!check(&rule(Top, 3.0), &[], 5.0), "nothing in the column means no cutoff");
    }

    #[test]
    fn above_and_below_the_average_leave_out_the_average_itself() {
        let sorted = [10.0, 20.0, 30.0, 30.0, 100.0];
        let facts = column_facts(&rule(AboveAverage, 0.0), &sorted);
        assert!((facts.average - 38.0).abs() < 1e-9);
        let above = rule(AboveAverage, 0.0);
        assert!(passes(&above, &facts, Some(100.0)) && !passes(&above, &facts, Some(38.0)) && !passes(&above, &facts, Some(30.0)));
        let below = rule(BelowAverage, 0.0);
        assert!(passes(&below, &facts, Some(30.0)) && !passes(&below, &facts, Some(38.0)) && !passes(&below, &facts, Some(100.0)));
        assert_eq!(column_facts(&above, &[]).average, 0.0, "an empty column averages nothing");
    }

    #[test]
    fn a_value_that_is_not_a_number_passes_only_does_not_equal() {
        let facts = ColumnFacts::default();
        for op in [Equals, Greater, Less, Between, Top, Bottom, AboveAverage, BelowAverage] {
            assert!(!passes(&rule(op, 1.0), &facts, None), "{op:?}");
        }
        assert!(passes(&rule(NotEquals, 1.0), &facts, None));
    }
}
