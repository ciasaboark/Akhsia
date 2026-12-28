//! How well a name fits what was typed.

use std::fmt;
use std::ops::Deref;

/// The most letters of a text in which typos are looked for. A name is hardly ever longer.
const MOST_LETTERS: usize = 60;
/// More than any number of typos that is asked for.
const FAR: u8 = 100;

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
    /// The name, or what follows from one of its words on, starts with the text but for this many typos.
    Typos(u8),
}

impl Fit {
    /// Whether the name is most likely the one that is meant.
    pub(super) fn is_close(self) -> bool {
        self <= Self::LooseStart
    }
}

/// A name, prepared to be compared with what is typed. There can be a hundred thousand, so this is done only once.
#[derive(Clone, Default, Eq)]
pub(crate) struct SqlName {
    text: Box<str>,
    /// Its letters and digits in lower case.
    plain: Box<str>,
    /// Where words start in `plain`, as in `foo_bar`, `foo bar`, `fooBar` and `FOOBar`.
    starts: Box<[u32]>,
    letters: Letters,
}

impl From<&str> for SqlName {
    fn from(text: &str) -> Self {
        let (mut plain, mut starts) = (String::with_capacity(text.len()), Vec::new());
        let mut before = ' ';
        let mut values = text.chars().peekable();
        while let Some(value) = values.next() {
            let is_capital = value.is_uppercase() && (!before.is_uppercase() || values.peek().is_some_and(|next| next.is_lowercase()));
            if value.is_alphanumeric() && (!before.is_alphanumeric() || is_capital) {
                starts.push(plain.len() as u32);
            }
            before = value;
            if value.is_alphanumeric() {
                plain.extend(value.to_lowercase().filter(|value| value.is_alphanumeric()));
            }
        }
        Self { text: text.into(), letters: Letters::of(&plain), plain: plain.into(), starts: starts.into() }
    }
}

impl From<String> for SqlName {
    fn from(text: String) -> Self {
        Self::from(text.as_str())
    }
}

impl Deref for SqlName {
    type Target = str;

    fn deref(&self) -> &str {
        &self.text
    }
}

impl PartialEq for SqlName {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl PartialEq<&str> for SqlName {
    fn eq(&self, other: &&str) -> bool {
        *self.text == **other
    }
}

impl fmt::Debug for SqlName {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.text, to)
    }
}

/// Which letters are in a text. Some share a place, so that a letter can seem to be there, but never to be missing.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Letters(u64);

impl Letters {
    fn of(plain: &str) -> Self {
        Self(plain.chars().fold(0, |all, value| all | 1 << (u32::from(value) % 64)))
    }

    /// How many of these are not in `other`.
    fn missing_in(self, other: Self) -> u32 {
        (self.0 & !other.0).count_ones()
    }
}

/// What was typed, prepared to be compared with thousands of names.
pub(super) struct Typed<'a> {
    text: &'a str,
    plain: String,
    values: Vec<char>,
    letters: Letters,
    /// How many typos are overlooked.
    typos: usize,
}

impl<'a> Typed<'a> {
    pub(super) fn new(text: &'a str) -> Self {
        let mut plain = text.to_lowercase();
        plain.retain(char::is_alphanumeric);
        let values: Vec<char> = plain.chars().collect();
        let typos = match values.len() {
            // A number is no name.
            _ if values.first().is_none_or(|value| value.is_numeric()) => 0,
            ..=3 => 0,
            4..=7 => 1,
            8..=MOST_LETTERS => 2,
            _ => 0,
        };
        Self { text, letters: Letters::of(&plain), plain, values, typos }
    }

    /// Whether [`Self::typos`] can find anything.
    pub(super) fn can_have_typos(&self) -> bool {
        self.typos > 0
    }

    /// How `name` fits, without regard to case, or nothing when it does not.
    pub(super) fn fit(&self, name: &SqlName) -> Option<Fit> {
        // Most names lack one of the letters, which is quick to see.
        if self.letters.missing_in(name.letters) > 0 {
            return None;
        }
        if starts_with(name, self.text) {
            return Some(if name.len() == self.text.len() { Fit::Whole } else { Fit::Start });
        }
        if self.plain.is_empty() {
            return name.contains(self.text).then_some(Fit::Inside);
        }
        let at = name.plain.find(&self.plain);
        if at == Some(0) {
            return Some(Fit::LooseStart);
        }
        if fits_words(name, &self.plain) { Some(Fit::Words) } else { at.map(|_| Fit::Inside) }
    }

    /// How a `name` fits that does not without typos.
    pub(super) fn typos(&self, name: &SqlName) -> Option<Fit> {
        if self.typos == 0 || self.letters.missing_in(name.letters) as usize > self.typos {
            return None;
        }
        let starts = name.starts.iter().map(|&start| &name.plain[start as usize..]);
        let found = if self.plain.is_ascii() && name.plain.is_ascii() {
            starts.filter_map(|rest| typos(self.plain.as_bytes(), rest.as_bytes(), self.typos)).min()
        } else {
            let most = self.values.len() + self.typos;
            starts.filter_map(|rest| typos(&self.values, &rest.chars().take(most).collect::<Vec<_>>(), self.typos)).min()
        };
        found.map(Fit::Typos)
    }

    /// The same for one of the database's own words. There are few, so that less has to be typed, but the first letter has
    /// to be right.
    pub(super) fn typos_in_word(&self, word: &SqlName) -> Option<Fit> {
        let letters: Vec<char> = word.plain.chars().take(self.values.len() + self.typos.max(1)).collect();
        if self.values.is_empty() || letters.first() != self.values.first() {
            return None;
        }
        if self.values.len() == 3 {
            // Only a letter that is missing: `lft` for `left`.
            let is_missing = |at: usize| letters[..at].iter().chain(&letters[at + 1..]).eq(&self.values);
            return (letters.len() == 4 && (1..3).any(is_missing)).then_some(Fit::Typos(1));
        }
        if self.typos == 0 { None } else { typos(&self.values, &letters, self.typos).map(Fit::Typos) }
    }
}

/// The fewest typos with which `name` starts with `typed`, if that is at most `most`. A typo is a letter that is wrong,
/// missing or too many, or two that changed places. `typed` has at most [`MOST_LETTERS`].
fn typos<T: Copy + PartialEq>(typed: &[T], name: &[T], most: usize) -> Option<u8> {
    let name = &name[..name.len().min(typed.len() + most)];
    if name.len() + most < typed.len() {
        return None;
    }
    // The typos between the first letters of both, for each number of them. Only the last three rows are needed, and in
    // these what is near the middle, as the rest has too many typos.
    let mut rows = [[FAR; MOST_LETTERS + 4]; 3];
    for (count, cell) in rows[0].iter_mut().enumerate().take(most.min(name.len()) + 1) {
        *cell = count as u8;
    }
    for row in 1..=typed.len() {
        let (this, last, before) = (row % 3, (row + 2) % 3, (row + 1) % 3);
        let (from, to) = (row.saturating_sub(most), (row + most).min(name.len()));
        rows[this][from.saturating_sub(1)] = FAR;
        rows[this][to + 1] = FAR;
        if from == 0 {
            rows[this][0] = row as u8;
        }
        let mut fewest = if from == 0 { row as u8 } else { FAR };
        for at in from.max(1)..=to {
            let is_same = typed[row - 1] == name[at - 1];
            let mut count = (rows[last][at - 1] + u8::from(!is_same)).min(rows[this][at - 1] + 1);
            if at < row + most {
                count = count.min(rows[last][at] + 1);
            }
            if row > 1 && at > 1 && typed[row - 1] == name[at - 2] && typed[row - 2] == name[at - 1] {
                count = count.min(rows[before][at - 2] + 1);
            }
            rows[this][at] = count;
            fewest = fewest.min(count);
        }
        // Letters that changed places can still save one.
        if usize::from(fewest) > most + 1 {
            return None;
        }
    }
    let last = &rows[typed.len() % 3][typed.len().saturating_sub(most)..=name.len()];
    last.iter().min().copied().filter(|count| usize::from(*count) <= most)
}

pub(super) fn starts_with(name: &str, typed: &str) -> bool {
    match name.get(..typed.len()) {
        Some(start) if start.eq_ignore_ascii_case(typed) => true,
        _ => !typed.is_ascii() && name.to_lowercase().starts_with(&typed.to_lowercase()),
    }
}

/// Whether `wanted` can be put together from the starts of words in `name`, in their order. Words can be left out.
fn fits_words(name: &SqlName, wanted: &str) -> bool {
    // Which lengths of `wanted` the words so far can make up.
    let mut reached = vec![false; wanted.len() + 1];
    reached[0] = true;
    let ends = name.starts.iter().skip(1).copied().chain([name.plain.len() as u32]);
    for (&start, end) in name.starts.iter().zip(ends) {
        let word = &name.plain[start as usize..end as usize];
        // From the longest, so that a word is used only once.
        for from in (0..wanted.len()).rev() {
            if !reached[from] {
                continue;
            }
            let mut to = from;
            for (one, other) in word.chars().zip(wanted[from..].chars()) {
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
            assert_eq!(Typed::new(typed).fit(&name.into()), expected, "{typed} for {name}");
        }
    }

    #[test]
    fn typos_are_overlooked_when_enough_is_typed() {
        for (typed, name, expected) in [
            ("foba", "foobar", Some(1)),
            ("foba", "foo_bar", Some(1)),
            ("ordres", "Orders", Some(1)),
            ("ordxrs", "orders", Some(1)),
            ("orrders", "orders", Some(1)),
            ("custmoer", "old_customer_addresses", Some(1)),
            ("invioce", "TaxInvoices", Some(1)),
            ("cusotmres", "customers", Some(2)),
            ("größre", "Größer", Some(1)),
            // Too short, too many, not at the start of a word, or a number.
            ("prd", "orders", None),
            ("foabr", "foobar", None),
            ("cusotmresx", "customers", None),
            ("stmoer", "customer", None),
            ("2024", "2023_sales", None),
            ("", "orders", None),
        ] {
            assert_eq!(Typed::new(typed).typos(&name.into()), expected.map(Fit::Typos), "{typed} for {name}");
        }
        assert_eq!(Typed::new(&"a".repeat(1000)).typos(&"a".repeat(1000).as_str().into()), None);
        assert_eq!(Typed::new(&"ab".repeat(30)).typos(&"ab".repeat(40).as_str().into()), Some(Fit::Typos(0)));
    }

    #[test]
    fn typos_in_words_need_the_first_letter() {
        for (typed, word, expected) in [
            ("lft", "LEFT JOIN", Some(1)),
            ("frm", "FROM", Some(1)),
            ("LEF", "LEFT", None),
            ("slect", "SELECT", Some(1)),
            ("gruop", "GROUP BY", Some(1)),
            ("jion", "JOIN", Some(1)),
            ("subtsr", "SUBSTR", Some(1)),
            ("distnict", "DISTINCT", Some(1)),
            ("dsitnict", "DISTINCT", Some(2)),
            // Another first letter, a wrong letter in a short text, two missing, or in a later word.
            ("cnt", "INTO", None),
            ("inv", "INTO", None),
            ("grp", "GROUP", None),
            ("in", "INTO", None),
            ("jion", "LEFT JOIN", None),
            ("", "LEFT", None),
            ("lft", "L", None),
        ] {
            assert_eq!(Typed::new(typed).typos_in_word(&word.into()), expected.map(Fit::Typos), "{typed} for {word}");
        }
    }

    /// The quick way against the one from the textbook.
    #[test]
    fn typos_are_counted_as_by_hand() {
        let count = |typed: &[u8], name: &[u8], most: usize| {
            let name = &name[..name.len().min(typed.len() + most)];
            let mut table = vec![vec![0; name.len() + 1]; typed.len() + 1];
            for row in 0..=typed.len() {
                for at in 0..=name.len() {
                    table[row][at] = if row == 0 || at == 0 {
                        row + at
                    } else {
                        let is_swapped = row > 1 && at > 1 && typed[row - 1] == name[at - 2] && typed[row - 2] == name[at - 1];
                        let changed = table[row - 1][at - 1] + usize::from(typed[row - 1] != name[at - 1]);
                        let swapped = if is_swapped { table[row - 2][at - 2] + 1 } else { usize::MAX };
                        changed.min(swapped).min(table[row - 1][at] + 1).min(table[row][at - 1] + 1)
                    };
                }
            }
            table[typed.len()].iter().min().copied().filter(|count| *count <= most).map(|count| count as u8)
        };
        let mut seed = 7_u64;
        let mut random = |below: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) % below
        };
        for _ in 0..20_000 {
            let mut text = |most| (0..random(most)).map(|_| b'a' + random(3) as u8).collect::<Vec<_>>();
            let (typed, name) = (text(12), text(14));
            let most = random(3) as usize;
            assert_eq!(typos(&typed, &name, most), count(&typed, &name, most), "{typed:?} {name:?} {most}");
        }
    }
}
