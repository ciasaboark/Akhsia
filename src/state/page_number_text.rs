//! Fits a page number widget's text into the width it has.

/// Text that replaces what a long part loses.
const ELLIPSIS: &str = "...";

/// Separates the page set name from the text that follows it.
const SET_NAME_SEPARATOR: &str = " \u{b7} ";

/// The pieces of a page number widget's text, before any shortening.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PageNumberText {
    /// Name of the page set the page belongs to.
    pub(crate) set_name: String,
    /// Text typed before the number.
    pub(crate) prefix: String,
    /// The formatted number with any column letters, such as `12B`.
    pub(crate) number: String,
    /// Text typed after the number.
    pub(crate) suffix: String,
}

/// How much of one part is still shown.
#[derive(Clone, Copy)]
struct Part<'a> {
    text: &'a str,
    /// Characters kept before the ellipsis; `None` once the part is gone.
    keep: Option<usize>,
}

impl<'a> Part<'a> {
    fn new(text: &'a str) -> Self {
        Self { text, keep: Some(text.chars().count()) }
    }

    /// Returns how many characters the part currently takes, dots included.
    fn shown_len(&self) -> usize {
        self.render().chars().count()
    }

    fn is_shown(&self) -> bool {
        self.keep.is_some() && !self.text.is_empty()
    }

    /// Shortens the part by one character; below the bare ellipsis the part disappears
    /// unless `floor` forbids it.
    fn shorten(&mut self, floor: Option<usize>) -> bool {
        let Some(keep) = self.keep else { return false };
        if self.text.is_empty() {
            return false;
        }
        if keep > 0 {
            self.keep = Some(keep - 1);
            true
        } else if floor.is_none() {
            self.keep = None;
            true
        } else {
            false
        }
    }

    fn render(&self) -> String {
        match self.keep {
            None => String::new(),
            Some(keep) if keep >= self.text.chars().count() => self.text.to_string(),
            Some(keep) => format!("{}{ELLIPSIS}", self.text.chars().take(keep).collect::<String>()),
        }
    }
}

impl PageNumberText {
    /// Returns the text with nothing shortened.
    pub(crate) fn full(&self) -> String {
        self.compose(Part::new(&self.set_name), Part::new(&self.prefix), Part::new(&self.number), Part::new(&self.suffix))
    }

    fn compose(&self, set_name: Part, prefix: Part, number: Part, suffix: Part) -> String {
        let mut text = String::new();
        if set_name.is_shown() && set_name.keep.is_some() {
            text.push_str(&set_name.render());
            text.push_str(SET_NAME_SEPARATOR);
        }
        text.push_str(&prefix.render());
        text.push_str(&number.render());
        text.push_str(&suffix.render());
        text
    }

    /// Returns the text shortened with `...` until `measure` says it fits `max_width`.
    ///
    /// The number matters most. Text before and after it come next, and the longer of the two
    /// is shortened first. The page set name is shortened first of all, and goes entirely
    /// before anything else is touched.
    pub(crate) fn fit(&self, max_width: f64, measure: &dyn Fn(&str) -> f64) -> String {
        let mut set_name = Part::new(&self.set_name);
        let mut prefix = Part::new(&self.prefix);
        let mut suffix = Part::new(&self.suffix);
        let mut number = Part::new(&self.number);
        loop {
            let text = self.compose(set_name, prefix, number, suffix);
            if measure(&text) <= max_width {
                return text;
            }
            if set_name.is_shown() {
                set_name.shorten(None);
            } else if prefix.is_shown() || suffix.is_shown() {
                // Prefix and suffix share a priority, so whichever is longer right now gives up
                // a character first; neither disappears while the other is still long.
                if prefix.shown_len() > suffix.shown_len() {
                    prefix.shorten(None);
                } else {
                    suffix.shorten(None);
                }
            } else if number.keep.is_some_and(|keep| keep > 1) {
                // The number never disappears completely.
                number.shorten(Some(1));
            } else {
                return text;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text() -> PageNumberText {
        PageNumberText {
            set_name: "Quarterly Sales".to_string(),
            prefix: "Page ".to_string(),
            number: "9999AA".to_string(),
            suffix: " of many".to_string(),
        }
    }

    /// One unit per character.
    fn width(text: &str) -> f64 {
        text.chars().count() as f64
    }

    #[test]
    fn everything_shows_when_it_fits() {
        assert_eq!(text().fit(100.0, &width), "Quarterly Sales \u{b7} Page 9999AA of many");
    }

    #[test]
    fn the_set_name_shortens_first() {
        let fitted = text().fit(30.0, &width);
        assert!(fitted.ends_with("Page 9999AA of many"), "{fitted}");
        assert!(fitted.contains("..."), "{fitted}");
        assert!(width(&fitted) <= 30.0);
    }

    #[test]
    fn the_set_name_goes_before_the_prefix_and_suffix_shrink() {
        // Without the name the rest is 19 wide; one unit less costs the prefix and suffix.
        let fitted = text().fit(19.0, &width);
        assert_eq!(fitted, "Page 9999AA of many");
        let tighter = text().fit(17.0, &width);
        assert!(tighter.contains("9999AA"), "{tighter}");
        assert!(tighter.contains("..."), "{tighter}");
        assert!(!tighter.contains("Quarterly"), "{tighter}");
    }

    #[test]
    fn the_longer_of_the_prefix_and_suffix_shrinks_first() {
        // The suffix is longer, so it gives way while the prefix stays whole.
        assert_eq!(text().fit(15.0, &width), "Page 9999AA ...");
        let both_long = PageNumberText {
            set_name: String::new(),
            prefix: "Chapter seven, ".to_string(),
            number: "12".to_string(),
            suffix: " of chapter seven".to_string(),
        };
        let fitted = both_long.fit(24.0, &width);
        assert!(fitted.contains("12"), "{fitted}");
        assert!(fitted.starts_with("Chapter") || fitted.starts_with("Chap") || fitted.starts_with("Cha"), "{fitted}");
        assert!(fitted.ends_with("..."), "{fitted}");
    }

    #[test]
    fn a_part_cut_to_nothing_leaves_only_dots_or_goes() {
        assert_eq!(text().fit(11.0, &width), "...9999AA");
    }

    #[test]
    fn the_number_is_the_last_thing_to_shrink() {
        let fitted = text().fit(6.0, &width);
        assert_eq!(fitted, "9999AA");
        let tiny = text().fit(5.0, &width);
        assert_eq!(tiny, "99...");
        let least = text().fit(1.0, &width);
        assert_eq!(least, "9...");
    }

    #[test]
    fn a_missing_set_name_adds_nothing() {
        let text = PageNumberText { set_name: String::new(), ..text() };
        assert_eq!(text.full(), "Page 9999AA of many");
    }
}
