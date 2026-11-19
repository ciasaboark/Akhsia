//! Rules on text. Pure: a value, what to look for and how, and whether it matches.

use crate::state::TextOpV1;

/// Whether a value passes a text rule. A blank is the empty text, so it contains nothing, and a
/// rule that asks for "not" something passes it.
///
/// With `ignore_case`, upper and lower case are the same letter. `wanted` empty asks nothing, so it
/// always passes: a rule with nothing written in it yet does not empty the chart.
pub(crate) fn matches(op: TextOpV1, value: Option<&str>, wanted: &str, ignore_case: bool) -> bool {
    if wanted.is_empty() {
        return true;
    }
    let text = value.unwrap_or("");
    let (text, wanted) = if ignore_case { (text.to_lowercase(), wanted.to_lowercase()) } else { (text.to_string(), wanted.to_string()) };
    match op {
        TextOpV1::Equals => text == wanted,
        TextOpV1::NotEquals => text != wanted,
        TextOpV1::Contains => text.contains(&wanted),
        TextOpV1::NotContains => !text.contains(&wanted),
        TextOpV1::StartsWith => text.starts_with(&wanted),
        TextOpV1::EndsWith => text.ends_with(&wanted),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TextOpV1::*;

    #[test]
    fn equals_and_does_not_equal_are_exact_unless_case_is_ignored() {
        assert!(matches(Equals, Some("Apple"), "Apple", false));
        assert!(!matches(Equals, Some("apple"), "Apple", false));
        assert!(matches(Equals, Some("apple"), "Apple", true));
        assert!(!matches(Equals, Some("Apple pie"), "Apple", true), "equals is the whole value");
        assert!(matches(NotEquals, Some("apple"), "Apple", false));
        assert!(!matches(NotEquals, Some("apple"), "Apple", true));
    }

    #[test]
    fn contains_and_does_not_contain_look_anywhere_in_the_value() {
        assert!(matches(Contains, Some("pineapple"), "apple", false));
        assert!(!matches(Contains, Some("pineApple"), "apple", false));
        assert!(matches(Contains, Some("pineApple"), "APPLE", true));
        assert!(!matches(NotContains, Some("pineapple"), "apple", false));
        assert!(matches(NotContains, Some("pear"), "apple", false));
        assert!(!matches(NotContains, Some("PINEAPPLE"), "apple", true));
    }

    #[test]
    fn starts_with_and_ends_with_look_at_the_ends_only() {
        assert!(matches(StartsWith, Some("apple pie"), "apple", false));
        assert!(!matches(StartsWith, Some("an apple"), "apple", false));
        assert!(matches(StartsWith, Some("Apple pie"), "aPPle", true));
        assert!(matches(EndsWith, Some("an apple"), "apple", false));
        assert!(!matches(EndsWith, Some("apple pie"), "apple", false));
        assert!(matches(EndsWith, Some("an APPLE"), "apple", true));
    }

    #[test]
    fn a_blank_is_the_empty_text() {
        assert!(!matches(Contains, None, "a", false));
        assert!(!matches(Equals, None, "a", false));
        assert!(!matches(StartsWith, None, "a", false));
        assert!(matches(NotContains, None, "a", false));
        assert!(matches(NotEquals, None, "a", false));
        assert!(!matches(Equals, Some(""), "a", false));
    }

    #[test]
    fn nothing_to_look_for_asks_nothing() {
        for op in [Equals, NotEquals, Contains, NotContains, StartsWith, EndsWith] {
            assert!(matches(op, Some("x"), "", false), "{op:?}");
            assert!(matches(op, None, "", true), "{op:?}");
        }
    }

    #[test]
    fn whitespace_counts_and_letters_beyond_ascii_fold_when_case_is_ignored() {
        assert!(!matches(Equals, Some("apple "), "apple", false));
        assert!(matches(Contains, Some("a b"), " ", false));
        assert!(matches(Equals, Some("ÉCOLE"), "école", true));
        assert!(!matches(Equals, Some("ÉCOLE"), "école", false));
    }
}
