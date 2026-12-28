//! How well a name fits what was typed.

/// From the best to the worst.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Fit {
    /// The name is the text.
    Whole,
    /// The name starts with the text.
    Start,
    /// It does so without its `_` and the like: `foob` for `foo_bar`.
    LooseStart,
    /// The text consists of the starts of words in the name: `bar` or `fb` for `foo_bar`.
    Words,
    /// The text is somewhere in the name.
    Inside,
}

impl Fit {
    /// Whether the name is most likely the one that is meant.
    pub(super) fn is_close(self) -> bool {
        self <= Self::LooseStart
    }
}

/// What was typed, prepared to be compared with thousands of names.
pub(super) struct Typed<'a> {
    text: &'a str,
    plain: String,
}

impl<'a> Typed<'a> {
    pub(super) fn new(text: &'a str) -> Self {
        Self { text, plain: plain(text) }
    }

    /// How `name` fits, without regard to case, or nothing when it does not.
    pub(super) fn fit(&self, name: &str) -> Option<Fit> {
        if starts_with(name, self.text) {
            return Some(if name.len() == self.text.len() { Fit::Whole } else { Fit::Start });
        }
        let Some(first) = self.plain.chars().next() else {
            return name.contains(self.text).then_some(Fit::Inside);
        };
        let all = plain(name);
        let at = all.find(&self.plain);
        if at == Some(0) {
            return Some(Fit::LooseStart);
        }
        // Without the first letter nothing fits, which is quick to see.
        if at.is_none() && !all.contains(first) {
            return None;
        }
        if fits_words(name, &self.plain) { Some(Fit::Words) } else { at.map(|_| Fit::Inside) }
    }
}

pub(super) fn starts_with(name: &str, typed: &str) -> bool {
    match name.get(..typed.len()) {
        Some(start) if start.eq_ignore_ascii_case(typed) => true,
        _ => !typed.is_ascii() && name.to_lowercase().starts_with(&typed.to_lowercase()),
    }
}

/// The letters and digits of `text` in lower case.
fn plain(text: &str) -> String {
    let mut text = text.to_lowercase();
    text.retain(char::is_alphanumeric);
    text
}

/// Whether `wanted` can be put together from the starts of words in `name`, in their order. Words can be left out. They
/// start as in `foo_bar`, `foo bar`, `fooBar` and `FOOBar`.
fn fits_words(name: &str, wanted: &str) -> bool {
    // Which lengths of `wanted` the words so far can make up.
    let mut reached = vec![false; wanted.len() + 1];
    reached[0] = true;
    let mut before = ' ';
    let mut values = name.char_indices().peekable();
    while let Some((at, value)) = values.next() {
        let is_capital = value.is_uppercase() && (!before.is_uppercase() || values.peek().is_some_and(|(_, next)| next.is_lowercase()));
        let is_start = value.is_alphanumeric() && (!before.is_alphanumeric() || is_capital);
        before = value;
        if !is_start {
            continue;
        }
        // From the longest, so that a word is used only once.
        for from in (0..wanted.len()).rev().filter(|&from| wanted.is_char_boundary(from)) {
            if !reached[from] {
                continue;
            }
            let mut to = from;
            for (one, other) in name[at..].chars().flat_map(char::to_lowercase).zip(wanted[from..].chars()) {
                if one != other {
                    break;
                }
                to += other.len_utf8();
                reached[to] = true;
            }
        }
    }
    reached[wanted.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_fit_from_their_start_to_anywhere() {
        for (typed, name, expected) in [
            ("", "foo_bar", Some(Fit::Start)),
            ("FOO_b", "foo_bar", Some(Fit::Start)),
            ("Foo_Bar", "foo_bar", Some(Fit::Whole)),
            ("foob", "foo_bar", Some(Fit::LooseStart)),
            ("foob", "Foo Bar", Some(Fit::LooseStart)),
            ("foo_b", "foobar", Some(Fit::LooseStart)),
            ("bar", "foo_bar", Some(Fit::Words)),
            ("fb", "foo_bar", Some(Fit::Words)),
            ("fb", "fooBar", Some(Fit::Words)),
            ("hs", "HTTPServer", Some(Fit::Words)),
            ("cuor", "customer_old_orders", Some(Fit::Words)),
            ("aab", "a_aa_b", Some(Fit::Words)),
            ("oba", "foobar", Some(Fit::Inside)),
            ("oba", "foo_bar", Some(Fit::Inside)),
            ("_", "foo_bar", Some(Fit::Inside)),
            ("öß", "Größe", Some(Fit::Inside)),
            ("größ", "Alte_GRößE", Some(Fit::Words)),
            ("fbr", "foo_bar", None),
            ("fobo", "foo_bar", None),
            ("bf", "foo_bar", None),
            ("_", "foobar", None),
        ] {
            assert_eq!(Typed::new(typed).fit(name), expected, "{typed} for {name}");
        }
    }
}
