//! The formats of date, time, and date and time prompts: checking them, and writing and reading values with them.
//!
//! They use the same Moment.js tokens as the rest of the app.

use crate::formatting::languages::{self, Language};
use crate::formatting::moment::{DateTimeParts, MomentPattern, Piece, ReadError, literal_text, needs_date, now, without_marks};
use crate::state::{PromptDateConfig, PromptDateDefaultKind, PromptDateTimeConfig, PromptTimeConfig, PromptTimeDefaultKind};

/// What a prompt asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PromptFormatKind {
    Date,
    Time,
    DateTime,
}

impl PromptFormatKind {
    fn name(self) -> &'static str {
        match self {
            Self::Date => "Date",
            Self::Time => "Time",
            Self::DateTime => "Date-time",
        }
    }
}

/// A format that a prompt can use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PromptFormat {
    kind: PromptFormatKind,
    pattern: MomentPattern,
    /// The language of names, AM/PM, ordinals and the formats such as `LL`.
    language: &'static Language,
    /// Whether that is the language of this computer because the prompt has none of its own.
    is_system: bool,
}

impl PromptFormat {
    /// Checks a format. `language` is the code of its language, or `None` for the one of this computer. The error is a
    /// message for the user.
    pub(crate) fn new(kind: PromptFormatKind, format: &str, language: Option<&str>) -> Result<Self, String> {
        let name = kind.name();
        if format.trim().is_empty() {
            return Err(format!("{name} format is required."));
        }
        let pattern = MomentPattern::parse(format.trim()).map_err(|error| format!("{name} format is not valid: {error}."))?;
        if kind == PromptFormatKind::Time
            && let Some(token) = pattern.token_with_date()
        {
            return Err(format!("Time format cannot use {token}, because a time has no date."));
        }
        let is_system = language.is_none();
        let language = match language {
            None => languages::system(),
            Some(code) => match languages::find(code) {
                Some(language) => language,
                None if pattern.needs_language() => {
                    return Err(format!("This version of Akhsia does not have the language {code}. Select another one."));
                }
                None => languages::english(),
            },
        };
        let whole = pattern.expanded(Some(language));
        let pieces = whole.pieces();
        if kind != PromptFormatKind::Time && !pieces.iter().any(says_date) {
            return Err(format!("{name} format must include a part of the date, such as YYYY, MM or DD."));
        }
        if kind != PromptFormatKind::Date && !pieces.iter().any(says_time) {
            return Err(format!("{name} format must include a part of the time, such as HH or mm."));
        }
        Ok(Self { kind, pattern, language, is_system })
    }

    /// The format as text.
    pub(crate) fn text(&self) -> String {
        self.pattern.text()
    }

    /// Writes a value for the query.
    pub(crate) fn write(&self, parts: &DateTimeParts) -> String {
        without_marks(&self.written_with_marks(parts))
    }

    fn written_with_marks(&self, parts: &DateTimeParts) -> String {
        // A date alone is at midnight.
        let parts = match self.kind {
            PromptFormatKind::Date => {
                DateTimeParts { hour: 0, minute: 0, second: 0, millis: 0, has_date: true, ..parts.clone() }.in_local_zone()
            }
            PromptFormatKind::Time => parts.clone(),
            PromptFormatKind::DateTime => DateTimeParts { has_date: true, ..parts.clone() },
        };
        self.pattern.format_in(&parts, Some(self.language)).unwrap_or_default()
    }

    /// The current date and time in this format, to show in an English sentence.
    pub(crate) fn example(&self) -> String {
        self.in_sentence(&self.write(&current()))
    }

    /// A value to show on its own: with the marks of its format for the direction of text, which the query does not get.
    pub(crate) fn shown(&self, value: &str) -> String {
        let read = self.read(value).ok().map(|(parts, _)| self.written_with_marks(&parts));
        read.filter(|shown| without_marks(shown) == value).unwrap_or_else(|| value.to_string())
    }

    /// A value to show in an English sentence. Without its own direction, a number at the start of a date in Arabic would
    /// be shown with the English before it, apart from the rest of the date.
    pub(crate) fn in_sentence(&self, value: &str) -> String {
        let shown = self.shown(value);
        if self.language.is_right_to_left() && self.pattern.needs_language() {
            format!("\u{2067}{shown}\u{2069}")
        } else {
            shown
        }
    }

    /// Whether the prompt has no language of its own, so that names depend on the computer that the report is used on.
    pub(crate) fn depends_on_computer(&self) -> bool {
        self.is_system && self.pattern.needs_language()
    }

    /// The language that a user has to know about: one that is not the language of this computer.
    pub(crate) fn foreign_language(&self) -> Option<&'static Language> {
        (self.pattern.needs_language() && self.language != languages::system()).then_some(self.language)
    }

    /// Reads a default that the author of the report typed. Without a language of its own, that was in the language of
    /// the author, which can be any.
    pub(crate) fn read_default(&self, value: &str) -> Result<(DateTimeParts, String), String> {
        self.read(value).or_else(|error| {
            let mut others = languages::all().iter().filter(|_| self.is_system && self.pattern.needs_language());
            let (parts, _) = others.find_map(|language| Self { language, ..self.clone() }.read(value).ok()).ok_or(error)?;
            let spelled = self.write(&parts);
            Ok((parts, spelled))
        })
    }

    /// Reads a value, and gives it with names and AM/PM spelled the way this format writes them.
    pub(crate) fn read(&self, value: &str) -> Result<(DateTimeParts, String), String> {
        let now = now(self.kind != PromptFormatKind::Time, self.kind != PromptFormatKind::Date);
        self.pattern.read(value.trim(), &now, self.language).map_err(|error| match error {
            ReadError::Form => {
                format!("{} value must match the format {}, such as {}.", self.kind.name(), self.text(), self.in_sentence(&self.write(&now)))
            }
            ReadError::Value => match self.kind {
                PromptFormatKind::Date => String::from("There is no such date."),
                PromptFormatKind::Time => String::from("There is no such time."),
                PromptFormatKind::DateTime => String::from("There is no such date and time."),
            },
        })
    }

    /// The formats of the date and of the time in a format for both, for the inputs that ask for only one of them. When
    /// the two are mixed, these are the usual formats.
    pub(crate) fn date_and_time(&self) -> (Self, Self) {
        let whole = self.pattern.expanded(Some(self.language));
        let pieces = whole.pieces();
        let part = |kind, says: fn(&Piece) -> bool, other: fn(&Piece) -> bool, usual: &str| {
            let first = pieces.iter().position(says);
            let last = pieces.iter().rposition(says);
            let part = first.zip(last).map(|(first, last)| &pieces[first..=last]).filter(|part| !part.iter().any(other));
            let pattern = part.map_or_else(
                || MomentPattern::parse(usual).expect("the usual format is valid"),
                |part| MomentPattern::from_pieces(part.to_vec()),
            );
            Self { kind, pattern, ..self.clone() }
        };
        (
            part(PromptFormatKind::Date, says_date, says_time, "YYYY-MM-DD"),
            part(PromptFormatKind::Time, says_time, says_date, "HH:mm:ss"),
        )
    }

    /// Whether times are written on a clock of 12 hours.
    pub(crate) fn uses_twelve_hours(&self) -> bool {
        self.has_token(&["h", "hh", "A", "a"])
    }

    /// Whether the seconds of a value are written.
    pub(crate) fn shows_seconds(&self) -> bool {
        self.has_token(&["s", "ss", "X", "x"])
    }

    fn has_token(&self, tokens: &[&str]) -> bool {
        self.pattern.expanded(Some(self.language)).pieces().iter().any(|piece| matches!(piece, Piece::Token(token) if tokens.contains(token)))
    }
}

fn says_date(piece: &Piece) -> bool {
    matches!(piece, Piece::Token(token) if needs_date(token))
}

fn says_time(piece: &Piece) -> bool {
    // A time zone alone is not a time, but belongs to one.
    matches!(piece, Piece::Token(token) if !needs_date(token) || matches!(*token, "X" | "x"))
}

/// The date that a default such as Tomorrow stands for on a day. `None` for one that is typed in.
pub(crate) fn default_date(kind: PromptDateDefaultKind, today: &DateTimeParts) -> Option<DateTimeParts> {
    let weekday = i64::from(today.weekday());
    let days = match kind {
        PromptDateDefaultKind::TypeIn => return None,
        PromptDateDefaultKind::Today => 0,
        PromptDateDefaultKind::Tomorrow => 1,
        PromptDateDefaultKind::Yesterday => -1,
        PromptDateDefaultKind::BeginningOfWeek => -weekday,
        PromptDateDefaultKind::EndOfWeek => 6 - weekday,
    };
    Some(today.clone().add_days(days))
}

/// The time that a default such as Noon stands for at a moment. `None` for one that is typed in.
pub(crate) fn default_time(kind: PromptTimeDefaultKind, now: &DateTimeParts) -> Option<DateTimeParts> {
    let at = |hour, minute, second, millis| DateTimeParts { hour, minute, second, millis, ..now.clone() }.in_local_zone();
    match kind {
        PromptTimeDefaultKind::TypeIn => None,
        PromptTimeDefaultKind::StartOfDay => Some(at(0, 0, 0, 0)),
        PromptTimeDefaultKind::Noon => Some(at(12, 0, 0, 0)),
        PromptTimeDefaultKind::EndOfDay => Some(at(23, 59, 59, 999)),
        PromptTimeDefaultKind::CurrentTime => Some(now.clone()),
        PromptTimeDefaultKind::StartOfHour => Some(at(now.hour, 0, 0, 0)),
    }
}

impl PromptDateConfig {
    /// The format, or what is wrong with it.
    pub(crate) fn format(&self) -> Result<PromptFormat, String> {
        PromptFormat::new(PromptFormatKind::Date, &self.date_format, self.language.as_deref())
    }
}

impl PromptTimeConfig {
    /// The format, or what is wrong with it.
    pub(crate) fn format(&self) -> Result<PromptFormat, String> {
        PromptFormat::new(PromptFormatKind::Time, &self.time_format, self.language.as_deref())
    }
}

impl PromptDateTimeConfig {
    /// The format, or what is wrong with it.
    pub(crate) fn format(&self) -> Result<PromptFormat, String> {
        PromptFormat::new(PromptFormatKind::DateTime, &self.date_time_format, self.language.as_deref())
    }
}

/// The current date and time.
pub(crate) fn current() -> DateTimeParts {
    now(true, true)
}

/// One moment made of the date of one and the time of another.
pub(crate) fn date_with_time(date: &DateTimeParts, time: &DateTimeParts) -> DateTimeParts {
    DateTimeParts {
        year: date.year,
        month: date.month,
        day: date.day,
        has_date: true,
        has_time: true,
        ..time.clone()
    }
    .in_local_zone()
}

/// Turns a format from before prompts used the Moment.js tokens into one that writes the same.
///
/// Those had `aa` for AM or PM, which is `A` now, and took every letter that was not one of their own as plain text.
pub(crate) fn from_old_format(kind: PromptFormatKind, format: &str) -> String {
    let letters = match kind {
        PromptFormatKind::Date => "YMD",
        PromptFormatKind::Time => "hHmsa",
        PromptFormatKind::DateTime => "YMDhHmsa",
    };
    let mut new = String::new();
    let mut rest = format;
    while let Some(letter) = rest.chars().next() {
        let is_token = letters.contains(letter);
        let end = rest
            .find(|ch: char| if is_token { ch != letter } else { letters.contains(ch) })
            .unwrap_or(rest.len());
        let (run, after) = rest.split_at(end);
        match run {
            "aa" => new.push('A'),
            run if is_token => new.push_str(run),
            run => new.push_str(&literal_text(run)),
        }
        rest = after;
    }
    new
}

#[cfg(test)]
mod tests {
    use super::PromptFormatKind::{Date, DateTime, Time};
    use super::*;

    fn at(text: &str) -> DateTimeParts {
        crate::formatting::moment::parse_temporal(text).unwrap().in_local_zone()
    }

    #[test]
    fn formats_are_checked() {
        for (kind, format) in [
            (Date, "YYYY-MM-DD"),
            (Date, "MMM"),
            (Date, "MMMM"),
            (Date, "dddd, MMMM Do, YYYY"),
            (Date, "YYYY-MM-DD HH:mm:ss"),
            (Date, "LL"),
            (Date, "X"),
            (Time, "h:mm A"),
            (Time, "HH"),
            (Time, "HH:mm Z"),
            (DateTime, "HH:mm:ss YYYY-MM-DD"),
            (DateTime, "LLLL"),
            (DateTime, "YYYY-MM-DD[T]HH:mm:ssZ"),
        ] {
            assert!(PromptFormat::new(kind, format, Some("en-US")).is_ok(), "{format}");
        }
        for (kind, format, message) in [
            (Date, " ", "Date format is required."),
            (Date, "HH:mm", "Date format must include a part of the date, such as YYYY, MM or DD."),
            (Date, "[Year] YYYY [", "Date format is not valid: a [ has no closing ]."),
            (Time, "HH:mm MMM", "Time format cannot use MMM, because a time has no date."),
            (Time, "[noon]", "Time format must include a part of the time, such as HH or mm."),
            (DateTime, "YYYY-MM-DD", "Date-time format must include a part of the time, such as HH or mm."),
            (DateTime, "HH:mm", "Date-time format must include a part of the date, such as YYYY, MM or DD."),
        ] {
            assert_eq!(PromptFormat::new(kind, format, Some("en-US")).unwrap_err(), message);
        }
    }

    #[test]
    fn a_value_can_be_only_the_name_of_a_month() {
        let at = at("2026-01-15 13:45:06");
        for (format, value) in [("MMM", "Jan"), ("MMMM", "January")] {
            let format = PromptFormat::new(Date, format, Some("en-US")).unwrap();
            assert_eq!(format.write(&at), value);
            let (read, spelled) = format.read(&value.to_lowercase()).unwrap();
            assert_eq!((read.month, spelled.as_str()), (1, value));
        }
        assert_eq!(PromptFormat::new(Date, "YYYY-MM-DD HH:mm", Some("en-US")).unwrap().write(&at), "2026-01-15 00:00");
    }

    #[test]
    fn a_format_is_divided_into_date_and_time() {
        for (format, date, time) in [
            ("YYYY-MM-DD HH:mm:ss", "YYYY-MM-DD", "HH:mm:ss"),
            ("YYYY-MM-DD[T]HH:mm:ssZ", "YYYY-MM-DD", "HH:mm:ssZ"),
            ("h:mm A [on] MMMM Do", "MMMM Do", "h:mm A"),
            ("LLL", "MMMM D, YYYY", "h:mm A"),
            ("YYYY HH:mm MM", "YYYY-MM-DD", "HH:mm"),
            ("X", "YYYY-MM-DD", "HH:mm:ss"),
        ] {
            let (date_format, time_format) = PromptFormat::new(DateTime, format, Some("en-US")).unwrap().date_and_time();
            assert_eq!((date_format.text().as_str(), time_format.text().as_str()), (date, time), "{format}");
        }
    }

    #[test]
    fn default_dates_follow_the_day() {
        // A Tuesday.
        let today = at("2026-12-29 13:45:06");
        let format = PromptFormat::new(Date, "YYYY-MM-DD", Some("en-US")).unwrap();
        for (kind, date) in [
            (PromptDateDefaultKind::Today, "2026-12-29"),
            (PromptDateDefaultKind::Tomorrow, "2026-12-30"),
            (PromptDateDefaultKind::Yesterday, "2026-12-28"),
            (PromptDateDefaultKind::BeginningOfWeek, "2026-12-27"),
            (PromptDateDefaultKind::EndOfWeek, "2027-01-02"),
        ] {
            assert_eq!(format.write(&default_date(kind, &today).unwrap()), date);
        }
        assert_eq!(default_date(PromptDateDefaultKind::TypeIn, &today), None);
    }

    /// Old formats write exactly what they did before.
    #[test]
    fn old_formats_are_converted() {
        for (kind, old, new, value) in [
            (Date, "YYYY-MM-DD", "YYYY-MM-DD", "2026-01-05"),
            (Date, "D de M de YY", "D [de] M [de] YY", "5 de 1 de 26"),
            (Date, "Do/M/YYYY", "D[o/]M/YYYY", "5o/1/2026"),
            (Date, "YYYY-MM-DD h", "YYYY-MM-DD [h]", "2026-01-05 h"),
            (Date, "[YYYY]MM]DD", "[[]YYYY[]]MM[]]DD", "[2026]01]05"),
            (Time, "hh:mm aa", "hh:mm A", "03:04 PM"),
            (Time, "h:mm a", "h:mm a", "3:04 pm"),
            (Time, "HH h", "HH h", "15 3"),
            (Time, "HH:mm Zulu", "HH:mm [Zulu]", "15:04 Zulu"),
            (DateTime, "YYYY-MM-DDTHH:mm:ss", "YYYY-MM-DD[T]HH:mm:ss", "2026-01-05T15:04:09"),
            (DateTime, "MM/DD/YYYY hh:mm:ss aa", "MM/DD/YYYY hh:mm:ss A", "01/05/2026 03:04:09 PM"),
        ] {
            assert_eq!(from_old_format(kind, old), new);
            assert_eq!(PromptFormat::new(kind, new, Some("en-US")).unwrap().write(&at("2026-01-05 15:04:09")), value);
        }
    }

    #[test]
    fn default_times_are_standard_ones() {
        let now = at("2026-12-29 13:45:06");
        let format = PromptFormat::new(Time, "HH:mm:ss", None).unwrap();
        for (kind, time) in [
            (PromptTimeDefaultKind::StartOfDay, "00:00:00"),
            (PromptTimeDefaultKind::Noon, "12:00:00"),
            (PromptTimeDefaultKind::EndOfDay, "23:59:59"),
            (PromptTimeDefaultKind::CurrentTime, "13:45:06"),
            (PromptTimeDefaultKind::StartOfHour, "13:00:00"),
        ] {
            assert_eq!(format.write(&default_time(kind, &now).unwrap()), time);
        }
        assert_eq!(default_time(PromptTimeDefaultKind::TypeIn, &now), None);
    }

    #[test]
    fn a_format_has_its_own_language() {
        let at = at("2026-03-05 13:45:06");
        let german = PromptFormat::new(Date, "LL", Some("de")).unwrap();
        assert_eq!(german.write(&at), "5. März 2026");
        assert_eq!(german.read("5. March 2026").unwrap().1, "5. März 2026");
        assert!(!german.depends_on_computer());
        // A language that this version does not know matters only when the format has names.
        assert!(PromptFormat::new(Date, "YYYY", Some("xx")).is_ok());
        assert!(PromptFormat::new(Date, "MMM", Some("xx")).unwrap_err().contains("language xx"));
        assert!(PromptFormat::new(Date, "MMM", None).unwrap().depends_on_computer());
        assert!(!PromptFormat::new(Date, "YYYY-MM-DD", None).unwrap().depends_on_computer());
    }

    /// The author may have another language than the user, when the prompt has none.
    #[test]
    fn a_typed_default_can_be_in_the_language_of_the_author() {
        let system = PromptFormat::new(Date, "D MMMM", None).unwrap();
        let (parts, spelled) = system.read_default("5 août").unwrap();
        assert_eq!((parts.month, parts.day), (8, 5));
        assert_eq!(spelled, system.write(&parts));
        assert!(system.read_default("5 nothing").is_err());
        assert!(PromptFormat::new(Date, "D MMMM", Some("de")).unwrap().read_default("5 août").is_err());
    }

    /// Marks for the direction of text are only on screen.
    #[test]
    fn right_to_left_dates_have_their_own_direction_in_a_sentence() {
        let at = at("2026-12-29 13:45:06");
        for code in ["ar", "he", "fa"] {
            let format = PromptFormat::new(Date, "D MMMM YYYY", Some(code)).unwrap();
            let value = format.write(&at);
            assert_eq!(value, without_marks(&value));
            assert_eq!(format.in_sentence(&value), format!("\u{2067}{value}\u{2069}"));
            assert_eq!(format.read(&format.in_sentence(&value)).unwrap().1, value, "it can be copied from there");
            let error = format.read("nothing").unwrap_err();
            assert!(error.contains("such as \u{2067}") && error.ends_with("\u{2069}."), "{error}");
        }
        let arabic = PromptFormat::new(Date, "L", Some("ar")).unwrap();
        assert_eq!(arabic.write(&at), "29/12/2026");
        assert_eq!(arabic.shown("29/12/2026"), "29/\u{200f}12/\u{200f}2026");
        assert_eq!(arabic.shown("29/12"), "29/12");
        for (format, code) in [("D MMMM YYYY", "de"), ("DD/MM/YYYY", "ar")] {
            let format = PromptFormat::new(Date, format, Some(code)).unwrap();
            assert_eq!(format.in_sentence(&format.write(&at)), format.write(&at));
        }
    }
}
