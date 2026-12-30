//! The languages that dates and times can be written in: names, AM/PM words, ordinals, formats and week rules.
//!
//! The data comes from Moment.js and is part of the app, so a language works the same on every computer, whether or not
//! it is installed there. `tools/languages/generate.js` makes it; see `languages/LICENSE-moment`.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{LazyLock, OnceLock};

use regex::Regex;
use relm4::gtk::glib;
use serde::Deserialize;

/// One language, or its variant for a region.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Language {
    /// Its code, such as `de` or `de-AT`. Reports are saved with it.
    pub(crate) code: String,
    /// Its name in the language itself.
    pub(crate) name: String,
    /// Its name in English.
    pub(crate) english: String,
    pub(super) months: Names,
    pub(super) months_short: Names,
    /// From Sunday, like the others.
    pub(super) weekdays: Names,
    pub(super) weekdays_short: Vec<String>,
    pub(super) weekdays_min: Vec<String>,
    /// The patterns of the tokens `L` to `LLLL` and `l` to `llll`.
    formats: HashMap<String, String>,
    ordinals: Vec<Ordinals>,
    /// The words for the parts of the day: from which minute, for the token `A`, and for `a`.
    halves: Vec<(u32, String, String)>,
    /// The first day of the week, from 0 for Sunday, and the number that decides which week is the first.
    week: (i32, i32),
}

/// The names of the months or weekdays.
#[derive(Debug, Deserialize)]
pub(super) struct Names {
    usual: Vec<String>,
    /// Other forms, for a pattern with something else around the name, such as a day before the month.
    #[serde(default)]
    when: Vec<Form>,
}

#[derive(Debug, Deserialize)]
struct Form {
    like: String,
    #[serde(skip)]
    regex: OnceLock<Regex>,
    names: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Ordinals {
    /// The tokens of the numbers.
    r#for: Vec<String>,
    /// How most numbers are written, with `{}` for the number.
    usual: String,
    other: HashMap<String, Vec<u32>>,
}

impl Names {
    /// The name with this index, in the form for the pattern that it is in.
    pub(super) fn get(&self, index: u32, pattern: &str) -> &str {
        let form = self.when.iter().find(|form| {
            form.regex.get_or_init(|| Regex::new(&form.like).expect("the language data has valid expressions")).is_match(pattern)
        });
        &form.map_or(&self.usual, |form| &form.names)[index as usize]
    }

    /// Every form of every name, with its index.
    pub(super) fn all(&self) -> impl Iterator<Item = (usize, &str)> {
        std::iter::once(&self.usual)
            .chain(self.when.iter().map(|form| &form.names))
            .flat_map(|names| names.iter().map(String::as_str).enumerate())
    }
}

impl PartialEq for Language {
    fn eq(&self, other: &Self) -> bool {
        self.code == other.code
    }
}

impl Eq for Language {}

impl Language {
    /// The pattern of one of the tokens for a whole date or time, such as `LL`.
    pub(super) fn format(&self, token: &str) -> Option<&str> {
        self.formats.get(token).map(String::as_str)
    }

    /// A number as an ordinal. `token` is the one that writes the number itself, such as `D`.
    pub(super) fn ordinal(&self, token: &str, number: u32) -> String {
        let form = self.ordinals.iter().find(|ordinals| ordinals.r#for.iter().any(|name| name == token)).map_or("{}", |ordinals| {
            ordinals.other.iter().find(|(_, numbers)| numbers.contains(&number)).map_or(ordinals.usual.as_str(), |(form, _)| form)
        });
        form.replace("{}", &number.to_string())
    }

    /// The word for a part of the day, such as PM.
    pub(super) fn half(&self, minute: u32, lower: bool) -> &str {
        let (_, upper, small) =
            self.halves.iter().rev().find(|(start, ..)| *start <= minute).expect("the first part of the day starts at 0");
        if lower { small } else { upper }
    }

    /// Every word for a part of the day, with the minutes that it is written for.
    pub(super) fn halves(&self) -> Vec<(&str, Vec<Range<u32>>)> {
        let mut words: Vec<(&str, Vec<Range<u32>>)> = Vec::new();
        for (index, (start, upper, lower)) in self.halves.iter().enumerate() {
            let range = *start..self.halves.get(index + 1).map_or(24 * 60, |(next, ..)| *next);
            for word in [upper.as_str(), lower.as_str()] {
                match words.iter_mut().find(|(known, _)| *known == word) {
                    Some((_, ranges)) if ranges.contains(&range) => {}
                    Some((_, ranges)) => ranges.push(range.clone()),
                    None => words.push((word, vec![range.clone()])),
                }
            }
        }
        words
    }

    /// Whether it is written from right to left.
    pub(crate) fn is_right_to_left(&self) -> bool {
        self.months.usual[0].contains(|ch| matches!(ch, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}'))
    }

    /// The first day of the week, from 0 for Sunday, and the number that decides which week is the first.
    pub(super) fn week(&self) -> (i32, i32) {
        self.week
    }
}

/// Every language, sorted by its English name.
pub(crate) fn all() -> &'static [Language] {
    static LANGUAGES: LazyLock<Vec<Language>> =
        LazyLock::new(|| serde_json::from_str(include_str!("languages/languages.json")).expect("the language data is valid"));
    &LANGUAGES
}

/// The language with a code, if this version of the app has it.
pub(crate) fn find(code: &str) -> Option<&'static Language> {
    all().iter().find(|language| language.code.eq_ignore_ascii_case(code))
}

/// American English, for whatever has no language of its own.
pub(crate) fn english() -> &'static Language {
    find("en-US").expect("American English is in the language data")
}

/// The language that this computer uses for dates and times.
pub(crate) fn system() -> &'static Language {
    static SYSTEM: OnceLock<&Language> = OnceLock::new();
    SYSTEM.get_or_init(|| {
        let named = ["LC_ALL", "LC_TIME", "LANG"].iter().find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()));
        // Windows and macOS do not set these. GLib asks the system there.
        let names = named.map_or_else(|| glib::language_names().iter().map(ToString::to_string).collect(), |name| vec![name]);
        names.iter().find_map(|name| for_locale(name)).unwrap_or_else(english)
    })
}

/// The language that fits the name of a locale best, such as `de_LU.UTF-8`.
fn for_locale(locale: &str) -> Option<&'static Language> {
    let (locale, modifier) = locale.split_once('@').unwrap_or((locale, ""));
    let code = locale.split('.').next()?.replace('_', "-");
    let language = code.split('-').next()?;
    if modifier.eq_ignore_ascii_case("latin")
        && let Some(found) = find(&format!("{language}-Latn"))
    {
        return Some(found);
    }
    if modifier.eq_ignore_ascii_case("cyrillic")
        && let Some(found) = find(&format!("{language}-Cyrl"))
    {
        return Some(found);
    }
    // Languages that are only there as a variant, or have another code.
    let usual = match language {
        "en" => "en-US",
        "zh" if code.contains("Hant") => "zh-TW",
        "zh" => "zh-CN",
        "sr" => "sr-Cyrl",
        "uz" => "uz-Latn",
        "no" => "nb",
        "ku" => "kmr",
        "pa" => "pa-IN",
        "hy" => "hy-AM",
        "ug" => "ug-CN",
        "oc" => "oc-lnc",
        "kok" | "gom" => "gom-Deva",
        "tl" => "fil",
        "iw" => "he",
        "in" => "id",
        language => language,
    };
    // Windows writes the script between the language and the region.
    let region = code.rsplit('-').next().map(|region| format!("{language}-{region}"));
    find(&code).or_else(|| find(&region?)).or_else(|| find(usual))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_is_complete() {
        assert!(all().len() > 130);
        let mut codes = std::collections::HashSet::new();
        for language in all() {
            assert!(codes.insert(&language.code), "{} is there twice", language.code);
            for (names, count) in [(&language.months, 12), (&language.months_short, 12), (&language.weekdays, 7)] {
                assert_eq!(names.usual.len(), count, "{}", language.code);
                assert!(names.when.iter().all(|form| form.names.len() == count && Regex::new(&form.like).is_ok()), "{}", language.code);
            }
            assert_eq!((language.weekdays_short.len(), language.weekdays_min.len()), (7, 7), "{}", language.code);
            assert_eq!(language.halves[0].0, 0, "{}", language.code);
            for token in ["L", "LT", "LTS", "LL", "LLL", "LLLL", "l", "ll", "lll", "llll"] {
                assert!(language.format(token).is_some_and(|format| !format.is_empty()), "{} {token}", language.code);
            }
        }
    }

    #[test]
    fn locales_find_their_language() {
        for (locale, code) in [
            ("en_US.UTF-8", "en-US"),
            ("de_DE.UTF-8@euro", "de"),
            ("de_AT", "de-AT"),
            ("de_LU.UTF-8", "de"),
            ("en_DK.utf8", "en-US"),
            ("en-GB", "en-GB"),
            ("no_NO", "nb"),
            ("sr_RS", "sr-Cyrl"),
            ("sr_RS@latin", "sr-Latn"),
            ("uz_UZ@cyrillic", "uz-Cyrl"),
            ("zh_SG.UTF-8", "zh-CN"),
            ("zh-Hant-TW", "zh-TW"),
            ("pt_BR", "pt-BR"),
        ] {
            assert_eq!(for_locale(locale).map(|language| language.code.as_str()), Some(code), "{locale}");
        }
        assert!(for_locale("C").is_none());
        assert!(for_locale("xx_YY").is_none());
    }

    #[test]
    fn some_languages_are_written_from_right_to_left() {
        let codes: Vec<_> = all().iter().filter(|language| language.is_right_to_left()).map(|language| language.code.as_str()).collect();
        let expected =
            ["ar", "ar-DZ", "ar-KW", "ar-LY", "ar-MA", "ar-PS", "ar-SA", "ar-TN", "ckb", "dv", "he", "fa", "sd", "ur", "ug-CN"];
        assert_eq!(codes, expected);
    }
}
