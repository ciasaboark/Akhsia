//! Combining the outcomes of several rules: all of them, or any one. Pure.

/// Combines what each rule said about a value. An outcome of `None` is a rule that asks nothing (it
/// is not filled in yet); it is left out of the count, so an unfinished rule neither lets a value
/// through an "all" that it would fail, nor opens an "any" that has other rules to satisfy.
///
/// With every rule asking nothing, or no rules at all, everything passes.
pub(crate) fn combine(outcomes: &[Option<bool>], any: bool) -> bool {
    let mut asked = outcomes.iter().flatten().peekable();
    if asked.peek().is_none() {
        return true;
    }
    if any { asked.any(|passed| *passed) } else { asked.all(|passed| *passed) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: Option<bool> = Some(true);
    const F: Option<bool> = Some(false);
    const OPEN: Option<bool> = None;

    #[test]
    fn all_passes_only_when_every_rule_does() {
        assert!(combine(&[T], false));
        assert!(combine(&[T, T, T], false));
        assert!(!combine(&[F], false));
        assert!(!combine(&[T, F], false));
        assert!(!combine(&[F, T], false));
        assert!(!combine(&[F, F], false));
        assert!(!combine(&[T, T, F], false));
    }

    #[test]
    fn any_passes_when_at_least_one_rule_does() {
        assert!(combine(&[T], true));
        assert!(combine(&[T, F], true));
        assert!(combine(&[F, T], true));
        assert!(combine(&[T, T], true));
        assert!(combine(&[F, F, T], true));
        assert!(!combine(&[F], true));
        assert!(!combine(&[F, F], true));
        assert!(!combine(&[F, F, F], true));
    }

    #[test]
    fn two_rules_follow_the_truth_tables_of_and_and_or() {
        for (a, b) in [(true, true), (true, false), (false, true), (false, false)] {
            assert_eq!(combine(&[Some(a), Some(b)], false), a && b, "{a} AND {b}");
            assert_eq!(combine(&[Some(a), Some(b)], true), a || b, "{a} OR {b}");
        }
    }

    #[test]
    fn three_rules_follow_the_truth_tables_too() {
        for bits in 0..8u8 {
            let rules: Vec<bool> = (0..3).map(|i| bits >> i & 1 == 1).collect();
            let outcomes: Vec<Option<bool>> = rules.iter().copied().map(Some).collect();
            assert_eq!(combine(&outcomes, false), rules.iter().all(|r| *r), "all of {rules:?}");
            assert_eq!(combine(&outcomes, true), rules.iter().any(|r| *r), "any of {rules:?}");
        }
    }

    #[test]
    fn no_rules_lets_everything_through() {
        assert!(combine(&[], false));
        assert!(combine(&[], true));
    }

    #[test]
    fn a_rule_that_asks_nothing_is_not_counted() {
        assert!(combine(&[OPEN], false) && combine(&[OPEN], true), "alone it asks nothing");
        assert!(combine(&[OPEN, OPEN], true));
        assert!(!combine(&[OPEN, F], false), "the other rule still has to pass");
        assert!(combine(&[OPEN, T], false));
        assert!(!combine(&[OPEN, F], true), "it does not open an 'any' that would fail");
        assert!(combine(&[F, OPEN, T], true));
        assert!(!combine(&[F, OPEN, T], false));
    }

    #[test]
    fn the_order_of_the_rules_does_not_matter() {
        let outcomes = [T, F, OPEN, T];
        let mut reversed = outcomes;
        reversed.reverse();
        for any in [false, true] {
            assert_eq!(combine(&outcomes, any), combine(&reversed, any));
        }
    }
}
