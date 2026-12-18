//! Rules on blanks and on true or false values. Pure.

/// Whether a value is blank: no value at all, or only spaces.
pub(crate) fn is_blank(value: Option<&str>) -> bool {
    value.is_none_or(|text| text.trim().is_empty())
}

/// Whether a value passes a rule that asks for a blank (`want_blank`) or for a value that is not.
pub(crate) fn blank_passes(value: Option<&str>, want_blank: bool) -> bool {
    is_blank(value) == want_blank
}

/// Whether a value is the true or false that was asked for. A value that is not a true or false
/// (and a blank) is neither.
pub(crate) fn boolean_passes(value: Option<&str>, wanted: bool) -> bool {
    value.and_then(crate::formatting::infer::parse_boolean) == Some(wanted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_and_spaces_are_blank() {
        assert!(is_blank(None) && is_blank(Some("")) && is_blank(Some("  \t")));
        assert!(!is_blank(Some("0")) && !is_blank(Some(" a ")) && !is_blank(Some("false")));
    }

    #[test]
    fn a_blank_rule_asks_for_blanks_or_for_everything_else() {
        assert!(blank_passes(None, true) && blank_passes(Some(" "), true) && !blank_passes(Some("x"), true));
        assert!(blank_passes(Some("x"), false) && blank_passes(Some("0"), false) && !blank_passes(None, false) && !blank_passes(Some(""), false));
    }

    #[test]
    fn true_and_false_are_read_the_way_the_application_reads_them() {
        for yes in ["true", "TRUE", "1", "yes"] {
            assert!(boolean_passes(Some(yes), true), "{yes}");
            assert!(!boolean_passes(Some(yes), false), "{yes}");
        }
        for no in ["false", "False", "0", "no"] {
            assert!(boolean_passes(Some(no), false), "{no}");
            assert!(!boolean_passes(Some(no), true), "{no}");
        }
    }

    #[test]
    fn a_value_that_is_neither_passes_neither() {
        for other in [Some("maybe"), Some(""), None] {
            assert!(!boolean_passes(other, true) && !boolean_passes(other, false), "{other:?}");
        }
    }
}
