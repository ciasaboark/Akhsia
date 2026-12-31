//! Date and time patterns that use Moment.js format tokens, plus parsing of result text.
//!
//! Reference: <https://momentjs.com/docs/#/displaying/>. Timezone tokens only display
//! information that the value carries; values are never converted between zones.

use relm4::gtk::glib;

use super::languages::{Language, system};

mod reading;

pub(crate) use reading::{ReadError, now};

/// Date and time components read from result text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DateTimeParts {
    pub(crate) year: i32,
    pub(crate) month: u32,
    pub(crate) day: u32,
    pub(crate) hour: u32,
    pub(crate) minute: u32,
    pub(crate) second: u32,
    pub(crate) millis: u32,
    /// Offset from UTC in minutes, when the text carried one.
    pub(crate) offset_minutes: Option<i32>,
    /// Zone name such as `UTC` or `EST`, when the text carried one.
    pub(crate) zone_name: Option<String>,
    /// True when the text had a date.
    pub(crate) has_date: bool,
    /// True when the text had a time of day.
    pub(crate) has_time: bool,
}

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September",
    "October", "November", "December",
];
const WEEKDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// Tokens in the order they must be tried, so longer tokens win over their prefixes.
const TOKENS: &[&str] = &[
    "LLLL", "LLL", "LTS", "LL", "LT", "L", "YYYY", "YY", "MMMM", "MMM", "MM", "Mo", "M", "DDDD", "DDDo", "DDD", "DD",
    "Do", "D", "dddd", "ddd", "dd", "do", "d", "E", "Qo", "Q", "WW", "Wo", "W", "GGGG", "GG", "HH", "H", "hh", "h", "kk", "k",
    "mm", "m", "ss", "s", "SSSSSSSSS", "SSSSSSSS", "SSSSSSS", "SSSSSS", "SSSSS", "SSSS", "SSS", "SS", "S", "A", "a", "ZZ", "Z",
    "z", "X", "x", "llll", "lll", "ll", "l", "gggg", "gg", "ww", "wo", "w", "e",
];

/// Which table of the format reference a token is listed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TokenSection {
    /// Year, month, day, weekday and week tokens.
    Date,
    /// Hour, minute, second, AM/PM, time zone and Unix time tokens.
    Time,
    /// The locale tokens that write a whole date or time, and literal text.
    Combined,
}

/// One row of the format reference: a token and what it writes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TokenDoc {
    pub(crate) token: &'static str,
    pub(crate) meaning: &'static str,
    pub(crate) section: TokenSection,
}

const fn doc(token: &'static str, meaning: &'static str, section: TokenSection) -> TokenDoc {
    TokenDoc { token, meaning, section }
}

/// The token that writes literal text; it is not in [`TOKENS`] because it has no letters.
pub(crate) const LITERAL_TOKEN: &str = "[text]";

/// Every token a pattern accepts, in the order the reference lists them.
///
/// A test keeps this in step with the parser: every token in [`TOKENS`] must be listed here.
pub(crate) const TOKEN_DOCS: &[TokenDoc] = &[
    doc("YYYY", "Year, four digits", TokenSection::Date),
    doc("YY", "Year, two digits", TokenSection::Date),
    doc("Q", "Quarter, 1 to 4", TokenSection::Date),
    doc("Qo", "Quarter, with ordinal (1st)", TokenSection::Date),
    doc("M", "Month number, 1 to 12", TokenSection::Date),
    doc("MM", "Month number, two digits", TokenSection::Date),
    doc("Mo", "Month number, with ordinal (3rd)", TokenSection::Date),
    doc("MMM", "Month name, abbreviated", TokenSection::Date),
    doc("MMMM", "Month name", TokenSection::Date),
    doc("D", "Day of the month, 1 to 31", TokenSection::Date),
    doc("DD", "Day of the month, two digits", TokenSection::Date),
    doc("Do", "Day of the month, with ordinal (1st)", TokenSection::Date),
    doc("DDD", "Day of the year, 1 to 366", TokenSection::Date),
    doc("DDDD", "Day of the year, three digits", TokenSection::Date),
    doc("DDDo", "Day of the year, with ordinal (65th)", TokenSection::Date),
    doc("d", "Day of the week, 0 (Sunday) to 6", TokenSection::Date),
    doc("do", "Day of the week, with ordinal (0th is Sunday)", TokenSection::Date),
    doc("dd", "Weekday, two letters", TokenSection::Date),
    doc("ddd", "Weekday name, abbreviated", TokenSection::Date),
    doc("dddd", "Weekday name", TokenSection::Date),
    doc("E", "ISO day of the week, 1 (Monday) to 7", TokenSection::Date),
    doc("W", "ISO week of the year, 1 to 53", TokenSection::Date),
    doc("WW", "ISO week of the year, two digits", TokenSection::Date),
    doc("Wo", "ISO week of the year, with ordinal (10th)", TokenSection::Date),
    doc("GGGG", "ISO week-numbering year", TokenSection::Date),
    doc("GG", "ISO week-numbering year, two digits", TokenSection::Date),
    doc("e", "Day of the week in your region, 0 to 6", TokenSection::Date),
    doc("w", "Week of the year in your region, 1 to 53", TokenSection::Date),
    doc("ww", "Week of the year in your region, two digits", TokenSection::Date),
    doc("wo", "Week of the year in your region, with ordinal (10th)", TokenSection::Date),
    doc("gggg", "Year of the week in your region", TokenSection::Date),
    doc("gg", "Year of the week in your region, two digits", TokenSection::Date),
    doc("H", "Hour, 0 to 23", TokenSection::Time),
    doc("HH", "Hour, 00 to 23", TokenSection::Time),
    doc("h", "Hour on a 12-hour clock, 1 to 12", TokenSection::Time),
    doc("hh", "Hour on a 12-hour clock, 01 to 12", TokenSection::Time),
    doc("k", "Hour, 1 to 24", TokenSection::Time),
    doc("kk", "Hour, 01 to 24", TokenSection::Time),
    doc("m", "Minute, 0 to 59", TokenSection::Time),
    doc("mm", "Minute, 00 to 59", TokenSection::Time),
    doc("s", "Second, 0 to 59", TokenSection::Time),
    doc("ss", "Second, 00 to 59", TokenSection::Time),
    doc("S", "Tenths of a second", TokenSection::Time),
    doc("SS", "Hundredths of a second", TokenSection::Time),
    doc("SSS", "Milliseconds, three digits", TokenSection::Time),
    doc("SSSS", "Ten-thousandths of a second; the digits after the third are zeros", TokenSection::Time),
    doc("SSSSS", "Hundred-thousandths of a second; the digits after the third are zeros", TokenSection::Time),
    doc("SSSSSS", "Millionths of a second; the digits after the third are zeros", TokenSection::Time),
    doc("SSSSSSS", "Ten-millionths of a second; the digits after the third are zeros", TokenSection::Time),
    doc("SSSSSSSS", "Hundred-millionths of a second; the digits after the third are zeros", TokenSection::Time),
    doc("SSSSSSSSS", "Billionths of a second; the digits after the third are zeros", TokenSection::Time),
    doc("A", "AM or PM", TokenSection::Time),
    doc("a", "am or pm", TokenSection::Time),
    doc("Z", "Offset from UTC with a colon, when the value has one", TokenSection::Time),
    doc("ZZ", "Offset from UTC without a colon, when the value has one", TokenSection::Time),
    doc("z", "Time zone abbreviation, when the value has one", TokenSection::Time),
    doc("X", "Unix timestamp in seconds", TokenSection::Time),
    doc("x", "Unix timestamp in milliseconds", TokenSection::Time),
    doc("L", "Date in your locale's format", TokenSection::Combined),
    doc("LT", "Time without seconds, in your locale's format", TokenSection::Combined),
    doc("LTS", "Time in your locale's format", TokenSection::Combined),
    doc("LL", "Long date", TokenSection::Combined),
    doc("LLL", "Long date with time", TokenSection::Combined),
    doc("LLLL", "Long date with weekday and time", TokenSection::Combined),
    doc("l", "Date in your locale's format, without leading zeros", TokenSection::Combined),
    doc("ll", "Long date with the month abbreviated", TokenSection::Combined),
    doc("lll", "Long date with time, with the month abbreviated", TokenSection::Combined),
    doc("llll", "Long date with weekday and time, with names abbreviated", TokenSection::Combined),
    doc(LITERAL_TOKEN, "Text between square brackets is written as it is", TokenSection::Combined),
];

/// The moment every example in the reference is written for.
fn example_moment() -> DateTimeParts {
    DateTimeParts {
        year: 2024,
        month: 3,
        day: 5,
        hour: 14,
        minute: 7,
        second: 9,
        millis: 123,
        offset_minutes: Some(120),
        zone_name: Some("EET".to_string()),
        has_date: true,
        has_time: true,
    }
}

/// The text of the moment 2024-03-05 14:07:09.123 +02:00 for one token, as the app would write it.
pub(crate) fn token_example(token: &str) -> String {
    if token == LITERAL_TOKEN {
        return "text".to_string();
    }
    MomentPattern::parse(token)
        .ok()
        .and_then(|pattern| pattern.format(&example_moment()))
        .unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Piece {
    /// Text that is written as it is, and how the pattern has it, such as `[at]`.
    Literal { text: String, source: String },
    Token(&'static str),
}

/// A compiled Moment pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MomentPattern {
    pieces: Vec<Piece>,
}

impl MomentPattern {
    /// Compiles a pattern, returning a short reason when it is not valid.
    pub(crate) fn parse(pattern: &str) -> Result<Self, String> {
        if pattern.trim().is_empty() {
            return Err("the pattern is empty".to_string());
        }
        // Any other pattern is accepted, also one with no tokens in it: the user may want the same
        // text written for every value. Only the trimmed text must be something, so "  " is not a
        // pattern but " 90 " is (and is written with its spaces).
        let mut pieces = Vec::new();
        compile(pattern, &mut pieces)?;
        Ok(Self { pieces })
    }

    /// Formats the parts, or returns `None` when the pattern needs a date the value lacks. Names come from this computer.
    pub(crate) fn format(&self, parts: &DateTimeParts) -> Option<String> {
        self.format_in(parts, None)
    }

    /// Like `format`, with the names, ordinals and formats of a language.
    pub(crate) fn format_in(&self, parts: &DateTimeParts, language: Option<&Language>) -> Option<String> {
        let whole = self.expanded(language);
        // Some languages write a name differently next to a day.
        let text = if language.is_some() { whole.source() } else { String::new() };
        whole.pieces.iter().map(|piece| piece.write(parts, language, &text)).collect()
    }

    /// The pattern with the tokens for a whole date or time replaced by what they stand for.
    pub(crate) fn expanded(&self, language: Option<&Language>) -> Self {
        let mut pieces = Vec::new();
        for piece in &self.pieces {
            match piece {
                Piece::Token(token) if token.starts_with(['L', 'l']) => expand(token, language, 0, &mut pieces),
                piece => pieces.push(piece.clone()),
            }
        }
        Self { pieces }
    }

    /// Whether what the pattern writes depends on the language.
    pub(crate) fn needs_language(&self) -> bool {
        self.pieces.iter().any(|piece| matches!(piece, Piece::Token(token) if needs_language(token)))
    }

    /// A pattern of these pieces.
    pub(crate) fn from_pieces(pieces: Vec<Piece>) -> Self {
        Self { pieces }
    }

    pub(crate) fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// The first token that needs a date.
    pub(crate) fn token_with_date(&self) -> Option<&'static str> {
        self.pieces.iter().find_map(|piece| match piece {
            Piece::Token(token) if needs_date(token) => Some(*token),
            _ => None,
        })
    }

    /// The pattern as text. Literal text with letters is in brackets.
    pub(crate) fn text(&self) -> String {
        self.pieces
            .iter()
            .map(|piece| match piece {
                Piece::Token(token) => (*token).to_string(),
                Piece::Literal { text, .. } => literal_text(text),
            })
            .collect()
    }

    /// The pattern as it was typed. The form of a name can depend on whether the text next to it is in brackets.
    fn source(&self) -> String {
        self.pieces
            .iter()
            .map(|piece| match piece {
                Piece::Token(token) => *token,
                Piece::Literal { source, .. } => source,
            })
            .collect()
    }
}

impl Piece {
    /// `pattern` is the whole pattern that this is a piece of.
    fn write(&self, parts: &DateTimeParts, language: Option<&Language>, pattern: &str) -> Option<String> {
        match self {
            Self::Literal { text, .. } => Some(text.clone()),
            Self::Token(token) => render_token(token, parts, language, pattern),
        }
    }
}

/// Appends what a token for a whole date or time stands for.
fn expand(token: &'static str, language: Option<&Language>, depth: u8, pieces: &mut Vec<Piece>) {
    let format = match (language, token) {
        // The formats of a language can use its other formats. Moment.js goes no deeper than this either.
        (Some(language), _) => language.format(token).filter(|_| depth < 5).map(String::from),
        (None, "LL") => Some(String::from("MMMM D, YYYY")),
        (None, "LLL") => Some(String::from("MMMM D, YYYY h:mm A")),
        (None, "LLLL") => Some(String::from("dddd, MMMM D, YYYY h:mm A")),
        (None, "ll") => Some(String::from("MMM D, YYYY")),
        (None, "lll") => Some(String::from("MMM D, YYYY h:mm A")),
        (None, "llll") => Some(String::from("ddd, MMM D, YYYY h:mm A")),
        (None, "l") => locale_date_pattern().map(|pattern| pattern.replace("MM", "M").replace("DD", "D")),
        _ => None,
    };
    let mut parts = Vec::new();
    match format {
        Some(format) if compile(&format, &mut parts).is_ok() => {
            for part in parts {
                match part {
                    Piece::Token(token) if token.starts_with(['L', 'l']) => expand(token, language, depth + 1, pieces),
                    part => pieces.push(part),
                }
            }
        }
        // The date as the computer writes it is the best there is.
        _ => pieces.push(Piece::Token(if token == "l" { "L" } else { token })),
    }
}

/// How to write a text in a pattern so that it stays as it is.
pub(crate) fn literal_text(text: &str) -> String {
    // Spaces around the text stay out of the brackets. A [ is in brackets of its own, which it would end otherwise.
    let bracketed = |part: &str| {
        let core = part.trim_matches(' ');
        let needs_brackets = core.contains(|ch: char| ch.is_alphabetic() || ch == ']');
        if needs_brackets { part.replacen(core, &format!("[{core}]"), 1) } else { part.to_string() }
    };
    text.split('[').map(bracketed).collect::<Vec<_>>().join("[[]")
}

/// The text without the invisible marks that only tell in which direction it is shown. Some Arabic formats have them.
pub(crate) fn without_marks(text: &str) -> String {
    text.chars().filter(|ch| !matches!(ch, '\u{200e}' | '\u{200f}' | '\u{61c}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).collect()
}

/// Whether a token writes something else in another language or region.
fn needs_language(token: &str) -> bool {
    matches!(token, "MMM" | "MMMM" | "dd" | "ddd" | "dddd" | "A" | "a" | "w" | "ww" | "gg" | "gggg" | "e")
        || token.ends_with('o')
        || token.starts_with(['L', 'l'])
}

/// Whether a token cannot be written for a time of day alone.
pub(crate) fn needs_date(token: &str) -> bool {
    matches!(
        token,
        "L" | "YYYY" | "YY" | "Q" | "MMMM" | "MMM" | "MM" | "M" | "DDDD" | "DDD" | "DD" | "Do" | "D"
            | "dddd" | "ddd" | "dd" | "d" | "E" | "WW" | "W" | "GGGG" | "GG" | "Qo" | "Mo" | "DDDo" | "do" | "Wo" | "X" | "x"
            | "LL" | "LLL" | "LLLL" | "l" | "ll" | "lll" | "llll" | "w" | "ww" | "wo" | "gg" | "gggg" | "e"
    )
}

/// Appends the pieces of `pattern`.
fn compile(pattern: &str, pieces: &mut Vec<Piece>) -> Result<(), String> {
    let mut rest = pattern;
    // The text since the last token, and how the pattern has it.
    let mut literal = (String::new(), String::new());
    let flush = |(text, source): &mut (String, String), pieces: &mut Vec<Piece>| {
        if !source.is_empty() {
            pieces.push(Piece::Literal { text: std::mem::take(text), source: std::mem::take(source) });
        }
    };
    while !rest.is_empty() {
        if let Some(inner) = rest.strip_prefix('[') {
            // As in Moment.js, the text goes on to the last ] before another [. Only `[[]` has a [ inside.
            let until_next = &inner[..inner.find('[').unwrap_or(inner.len())];
            let end = until_next.rfind(']').or_else(|| inner.find(']')).ok_or("a [ has no closing ]")?;
            literal.0.push_str(&inner[..end]);
            literal.1.push_str(&rest[..end + 2]);
            rest = &inner[end + 1..];
            continue;
        }
        if let Some(token) = TOKENS.iter().find(|token| rest.starts_with(**token)) {
            rest = &rest[token.len()..];
            flush(&mut literal, pieces);
            pieces.push(Piece::Token(token));
            continue;
        }
        let ch = rest.chars().next().unwrap_or(' ');
        literal.0.push(ch);
        literal.1.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    flush(&mut literal, pieces);
    Ok(())
}

/// Renders one token; `None` means the value cannot supply what the token needs.
///
/// Names come from `language`, or from this computer without one. `pattern` is the whole pattern, for names that depend on
/// what is next to them.
fn render_token(token: &str, parts: &DateTimeParts, language: Option<&Language>, pattern: &str) -> Option<String> {
    if needs_date(token) && !parts.has_date {
        return None;
    }
    let weekday = || weekday_index(parts.year, parts.month, parts.day);
    let hour12 = if parts.hour % 12 == 0 { 12 } else { parts.hour % 12 };
    let ordinal = |token, number| language.map_or_else(|| ordinal(number), |language| language.ordinal(token, number));
    // This computer has names, but does not say how its region counts weeks.
    let week = || local_week(parts.year, parts.month, parts.day, language.map_or_else(|| system().week(), Language::week));
    let half = |lower| match language {
        Some(language) => language.half(parts.hour * 60 + parts.minute, lower).to_string(),
        None => String::from(match (parts.hour < 12, lower) {
            (true, true) => "am",
            (true, false) => "AM",
            (false, true) => "pm",
            (false, false) => "PM",
        }),
    };
    Some(match token {
        "YYYY" => format!("{:04}", parts.year),
        "YY" => format!("{:02}", parts.year.rem_euclid(100)),
        "Q" => ((parts.month - 1) / 3 + 1).to_string(),
        "Qo" => ordinal("Q", (parts.month - 1) / 3 + 1),
        "M" => parts.month.to_string(),
        "Mo" => ordinal("M", parts.month),
        "MM" => format!("{:02}", parts.month),
        "MMM" => language.map_or_else(|| month_name(parts, true), |language| language.months_short.get(parts.month - 1, pattern).into()),
        "MMMM" => language.map_or_else(|| month_name(parts, false), |language| language.months.get(parts.month - 1, pattern).into()),
        "D" => parts.day.to_string(),
        "DD" => format!("{:02}", parts.day),
        "Do" => ordinal("D", parts.day),
        "DDD" => day_of_year(parts.year, parts.month, parts.day).to_string(),
        "DDDD" => format!("{:03}", day_of_year(parts.year, parts.month, parts.day)),
        "DDDo" => ordinal("DDD", day_of_year(parts.year, parts.month, parts.day)),
        "d" => weekday().to_string(),
        "do" => ordinal("d", weekday()),
        "dd" => match language {
            Some(language) => language.weekdays_min[weekday() as usize].clone(),
            None => weekday_name(parts, true).chars().take(2).collect(),
        },
        "ddd" => language.map_or_else(|| weekday_name(parts, true), |language| language.weekdays_short[weekday() as usize].clone()),
        "dddd" => language.map_or_else(|| weekday_name(parts, false), |language| language.weekdays.get(weekday(), pattern).into()),
        "E" => (if weekday() == 0 { 7 } else { weekday() }).to_string(),
        "W" => iso_week(parts.year, parts.month, parts.day).0.to_string(),
        "WW" => format!("{:02}", iso_week(parts.year, parts.month, parts.day).0),
        "Wo" => ordinal("W", iso_week(parts.year, parts.month, parts.day).0),
        "GG" => format!("{:02}", iso_week(parts.year, parts.month, parts.day).1.rem_euclid(100)),
        "GGGG" => format!("{:04}", iso_week(parts.year, parts.month, parts.day).1),
        "w" => week().0.to_string(),
        "ww" => format!("{:02}", week().0),
        "wo" => ordinal("w", week().0),
        "gg" => format!("{:02}", week().1.rem_euclid(100)),
        "gggg" => format!("{:04}", week().1),
        "e" => (weekday() as i32 - language.map_or_else(|| system().week(), Language::week).0).rem_euclid(7).to_string(),
        "H" => parts.hour.to_string(),
        "HH" => format!("{:02}", parts.hour),
        "h" => hour12.to_string(),
        "hh" => format!("{hour12:02}"),
        "k" => (if parts.hour == 0 { 24 } else { parts.hour }).to_string(),
        "kk" => format!("{:02}", if parts.hour == 0 { 24 } else { parts.hour }),
        "m" => parts.minute.to_string(),
        "mm" => format!("{:02}", parts.minute),
        "s" => parts.second.to_string(),
        "ss" => format!("{:02}", parts.second),
        "S" => (parts.millis / 100).to_string(),
        "SS" => format!("{:02}", parts.millis / 10),
        "SSS" => format!("{:03}", parts.millis),
        fraction if fraction.starts_with('S') => format!("{:03}{}", parts.millis, "0".repeat(fraction.len() - 3)),
        "A" => half(false),
        "a" => half(true),
        "Z" => parts.offset_minutes.map(|offset| format_offset(offset, true)).unwrap_or_default(),
        "ZZ" => parts.offset_minutes.map(|offset| format_offset(offset, false)).unwrap_or_default(),
        "z" => match (&parts.zone_name, parts.offset_minutes) {
            (Some(name), _) => name.clone(),
            (None, Some(0)) => "UTC".to_string(),
            _ => String::new(),
        },
        "X" => unix_seconds(parts)?.to_string(),
        "x" => (unix_seconds(parts)? * 1000 + i64::from(parts.millis)).to_string(),
        "L" => locale_text(parts, "%x")?,
        "LT" => without_seconds(&locale_text(parts, "%X")?),
        "LTS" => locale_text(parts, "%X")?,
        _ => return None,
    })
}

/// Formats an offset as `+05:00` or `+0500`.
fn format_offset(minutes: i32, colon: bool) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let (hours, mins) = (minutes.abs() / 60, minutes.abs() % 60);
    if colon { format!("{sign}{hours:02}:{mins:02}") } else { format!("{sign}{hours:02}{mins:02}") }
}

/// The English ordinal of a day number (`1st`, `22nd`).
fn ordinal(day: u32) -> String {
    let suffix = match (day % 100, day % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{day}{suffix}")
}

/// Formats through GLib so names and layouts follow the user's locale.
fn glib_text(parts: &DateTimeParts, format: &str) -> Option<String> {
    let seconds = f64::from(parts.second) + f64::from(parts.millis) / 1000.0;
    glib::DateTime::from_utc(parts.year, parts.month as i32, parts.day as i32, parts.hour as i32, parts.minute as i32, seconds)
        .ok()?
        .format(format)
        .ok()
        .map(|text| text.to_string())
}

/// The locale's own rendering for `L`, `LT` and `LTS`.
fn locale_text(parts: &DateTimeParts, format: &str) -> Option<String> {
    let mut parts = parts.clone();
    if !parts.has_date {
        // A time of day has no date; any valid date gives the same time text.
        parts.year = 2000;
        parts.month = 1;
        parts.day = 1;
    }
    glib_text(&parts, format)
}

/// The pattern of the computer's own format for dates, found by looking at what it writes. `None` when that cannot be told.
fn locale_date_pattern() -> Option<String> {
    let written = |parts: &DateTimeParts| locale_text(parts, "%x");
    // Every number in these is different, and has one digit where it can.
    let sample = DateTimeParts { year: 2033, month: 4, day: 5, ..example_moment() };
    let others = [
        DateTimeParts { year: 2044, month: 11, day: 22, ..example_moment() },
        DateTimeParts { year: 2009, month: 8, day: 31, ..example_moment() },
    ];
    let text = written(&sample)?;
    let mut rest = text.as_str();
    let mut pattern = String::new();
    while let Some(character) = rest.chars().next() {
        let token = ["YYYY", "YY", "MMMM", "MMM", "dddd", "ddd", "MM", "DD", "M", "D"].into_iter().find_map(|token| {
            let text = render_token(token, &sample, None, "")?;
            (!text.is_empty()).then(|| rest.strip_prefix(text.as_str()))?.map(|rest| (token, rest))
        });
        match token {
            Some((token, after)) => {
                pattern.push_str(token);
                rest = after;
            }
            None => {
                pattern.push_str(&literal_text(&character.to_string()));
                rest = &rest[character.len_utf8()..];
            }
        }
    }
    let found = MomentPattern::parse(&pattern).ok()?;
    others.iter().all(|parts| found.format(parts) == written(parts)).then_some(pattern)
}

/// Removes the seconds from a locale time such as `3:04:05 PM`.
fn without_seconds(text: &str) -> String {
    let bytes = text.as_bytes();
    for index in 0..bytes.len().saturating_sub(7) {
        let window = &bytes[index..index + 8];
        let digit = |offset: usize| window[offset].is_ascii_digit();
        if digit(0) && digit(1) && window[2] == b':' && digit(3) && digit(4) && window[5] == b':' && digit(6) && digit(7) {
            return format!("{}{}", &text[..index + 5], &text[index + 8..]);
        }
    }
    text.to_string()
}

fn month_name(parts: &DateTimeParts, short: bool) -> String {
    let english = MONTHS[(parts.month - 1) as usize];
    let sample = DateTimeParts { day: 1, hour: 0, minute: 0, second: 0, millis: 0, ..parts.clone() };
    glib_text(&sample, if short { "%b" } else { "%B" })
        .unwrap_or_else(|| if short { english[..3].to_string() } else { english.to_string() })
}

fn weekday_name(parts: &DateTimeParts, short: bool) -> String {
    let index = weekday_index(parts.year, parts.month, parts.day) as usize;
    let english = WEEKDAYS[index];
    // 2023-01-01 was a Sunday, so day `index + 1` of that month has the wanted weekday.
    let sample = DateTimeParts { year: 2023, month: 1, day: index as u32 + 1, hour: 0, minute: 0, second: 0, millis: 0, ..parts.clone() };
    glib_text(&sample, if short { "%a" } else { "%A" })
        .unwrap_or_else(|| if short { english[..3].to_string() } else { english.to_string() })
}

/// Days since 1970-01-01 for a proleptic Gregorian date.
fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let year = i64::from(year) - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month_index = i64::from((month + 9) % 12);
    let day_of_year = (153 * month_index + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The date that is a number of days since 1970-01-01.
fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_index + 2) / 5 + 1) as u32;
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 } as u32;
    ((year_of_era + era * 400 + i64::from(month <= 2)) as i32, month, day)
}

/// Weekday with Sunday as 0.
fn weekday_index(year: i32, month: u32, day: u32) -> u32 {
    (days_from_civil(year, month, day) + 4).rem_euclid(7) as u32
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn day_of_year(year: i32, month: u32, day: u32) -> u32 {
    (1..month).map(|m| days_in_month(year, m)).sum::<u32>() + day
}

/// ISO week number and the ISO year it belongs to.
fn iso_week(year: i32, month: u32, day: u32) -> (u32, i32) {
    let weekday = weekday_index(year, month, day);
    let iso_weekday = if weekday == 0 { 7 } else { weekday } as i32;
    let week = (day_of_year(year, month, day) as i32 - iso_weekday + 10) / 7;
    let weeks_in = |year: i32| -> i32 {
        let p = |y: i32| (y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400)).rem_euclid(7);
        if p(year) == 4 || p(year - 1) == 3 { 53 } else { 52 }
    };
    if week < 1 {
        (weeks_in(year - 1) as u32, year - 1)
    } else if week > weeks_in(year) {
        (1, year + 1)
    } else {
        (week as u32, year)
    }
}

/// The week and the year that it belongs to, by the rules of a region.
fn local_week(year: i32, month: u32, day: u32, (first_weekday, first_week): (i32, i32)) -> (u32, i32) {
    let days_in = |year: i32| if is_leap_year(year) { 366 } else { 365 };
    // How many days before the first week the year starts, as Moment.js works it out.
    let offset = |year: i32| {
        let forward = 7 + first_weekday - first_week;
        let weekday = (days_from_civil(year, 1, 1) + i64::from(forward) - 1 + 4).rem_euclid(7) as i32;
        forward - (7 + weekday - first_weekday) % 7 - 1
    };
    let weeks_in = |year: i32| (days_in(year) - offset(year) + offset(year + 1)) / 7;
    let week = (day_of_year(year, month, day) as i32 - offset(year) - 1).div_euclid(7) + 1;
    if week < 1 {
        ((week + weeks_in(year - 1)) as u32, year - 1)
    } else if week > weeks_in(year) {
        ((week - weeks_in(year)) as u32, year + 1)
    } else {
        (week as u32, year)
    }
}

/// Seconds since the Unix epoch; a value without an offset is read as UTC.
fn unix_seconds(parts: &DateTimeParts) -> Option<i64> {
    if !parts.has_date {
        return None;
    }
    let days = days_from_civil(parts.year, parts.month, parts.day);
    let local = days * 86_400 + i64::from(parts.hour) * 3600 + i64::from(parts.minute) * 60 + i64::from(parts.second);
    Some(local - i64::from(parts.offset_minutes.unwrap_or(0)) * 60)
}

/// The pattern used for the current date when a widget has none, or has an invalid one.
pub(crate) const DEFAULT_CURRENT_DATE_PATTERN: &str = "YYYY-MM-DD HH:mm";

/// The current local time as date and time parts, with the local offset and zone name.
fn now_parts() -> Option<DateTimeParts> {
    glib::DateTime::now_local().ok().map(|now| parts_of(&now))
}

/// A moment as date and time parts, with its offset and zone name.
pub(crate) fn parts_of(moment: &glib::DateTime) -> DateTimeParts {
    DateTimeParts {
        year: moment.year(),
        month: moment.month() as u32,
        day: moment.day_of_month() as u32,
        hour: moment.hour() as u32,
        minute: moment.minute() as u32,
        second: moment.second() as u32,
        millis: (moment.microsecond() / 1000) as u32,
        offset_minutes: Some((moment.utc_offset().as_microseconds() / 60_000_000) as i32),
        zone_name: Some(moment.timezone_abbreviation().to_string()),
        has_date: true,
        has_time: true,
    }
}

impl DateTimeParts {
    /// The same date and time with the offset and zone name that this place has then.
    pub(crate) fn in_local_zone(self) -> Self {
        let zone = glib::DateTime::from_local(
            self.year,
            self.month as i32,
            self.day as i32,
            self.hour as i32,
            self.minute as i32,
            f64::from(self.second),
        )
        .ok()
        .map(|moment| parts_of(&moment));
        let (offset_minutes, zone_name) = zone.map_or((None, None), |zone| (zone.offset_minutes, zone.zone_name));
        Self { offset_minutes, zone_name, ..self }
    }

    /// The date a number of days later, or earlier.
    pub(crate) fn add_days(self, days: i64) -> Self {
        let (year, month, day) = civil_from_days(days_from_civil(self.year, self.month, self.day) + days);
        Self { year, month, day, ..self }.in_local_zone()
    }

    /// The day of the week, with Sunday as 0.
    pub(crate) fn weekday(&self) -> u32 {
        weekday_index(self.year, self.month, self.day)
    }
}

/// Formats the current local time with a Moment pattern.
///
/// A missing or invalid pattern shows the default one, so a widget never goes blank.
pub(crate) fn current_date_text(pattern: Option<&str>) -> String {
    let Some(parts) = now_parts() else {
        return String::new();
    };
    pattern
        .and_then(|pattern| MomentPattern::parse(pattern).ok())
        .or_else(|| MomentPattern::parse(DEFAULT_CURRENT_DATE_PATTERN).ok())
        .and_then(|pattern| pattern.format(&parts))
        .unwrap_or_default()
}

/// Parses a date (`2024-03-05`), a time (`14:30[:05[.123]]` or `2:30 PM`) or both, with an optional zone.
pub(crate) fn parse_temporal(text: &str) -> Option<DateTimeParts> {
    let text = text.trim();
    let bytes = text.as_bytes();
    let is_date = bytes.len() >= 10
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[7] == b'-'
        && bytes[8..10].iter().all(u8::is_ascii_digit);
    if !is_date {
        return parse_time_and_zone(text, None);
    }
    let (year, month, day): (i32, u32, u32) = (text[..4].parse().ok()?, text[5..7].parse().ok()?, text[8..10].parse().ok()?);
    if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
        return None;
    }
    let rest = &text[10..];
    let date = DateTimeParts {
        year,
        month,
        day,
        hour: 0,
        minute: 0,
        second: 0,
        millis: 0,
        offset_minutes: None,
        zone_name: None,
        has_date: true,
        has_time: false,
    };
    if rest.is_empty() {
        return Some(date);
    }
    let time = rest.strip_prefix([' ', 'T', 't'])?.trim_start();
    parse_time_and_zone(time, Some(date))
}

/// Parses `HH:MM[:SS[.fff]]` followed by an optional AM or PM and an optional zone, onto `base` when there is one.
fn parse_time_and_zone(text: &str, base: Option<DateTimeParts>) -> Option<DateTimeParts> {
    let bytes = text.as_bytes();
    let mut index = 0;
    let number = |max_digits: usize, min_digits: usize, index: &mut usize| -> Option<u32> {
        let start = *index;
        while *index < bytes.len() && *index - start < max_digits && bytes[*index].is_ascii_digit() {
            *index += 1;
        }
        (*index - start >= min_digits).then(|| text[start..*index].parse().ok()).flatten()
    };
    let mut hour = number(2, 1, &mut index)?;
    if bytes.get(index) != Some(&b':') {
        return None;
    }
    index += 1;
    let minute = number(2, 2, &mut index)?;
    let mut second = 0;
    let mut millis = 0;
    if bytes.get(index) == Some(&b':') {
        index += 1;
        second = number(2, 2, &mut index)?;
        if bytes.get(index) == Some(&b'.') {
            index += 1;
            let start = index;
            while index < bytes.len() && bytes[index].is_ascii_digit() {
                index += 1;
            }
            if index == start {
                return None;
            }
            let digits: String = text[start..index].chars().take(3).collect();
            millis = format!("{digits:0<3}").parse().ok()?;
        }
    }
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let mut rest = text[index..].trim();
    // Only as a whole word: AMT is a zone.
    let word = rest.find(|ch: char| !ch.is_ascii_alphabetic()).map_or(rest, |end| &rest[..end]);
    let is_pm = word.eq_ignore_ascii_case("pm");
    if is_pm || word.eq_ignore_ascii_case("am") {
        if !(1..=12).contains(&hour) {
            return None;
        }
        hour = hour % 12 + if is_pm { 12 } else { 0 };
        rest = rest[word.len()..].trim_start();
    }
    let (offset_minutes, zone_name) = parse_zone(rest)?;
    let mut parts = base.unwrap_or(DateTimeParts {
        year: 1970,
        month: 1,
        day: 1,
        hour: 0,
        minute: 0,
        second: 0,
        millis: 0,
        offset_minutes: None,
        zone_name: None,
        has_date: false,
        has_time: false,
    });
    parts.hour = hour;
    parts.minute = minute;
    parts.second = second;
    parts.millis = millis;
    parts.offset_minutes = offset_minutes;
    parts.zone_name = zone_name;
    parts.has_time = true;
    Some(parts)
}

/// Parses nothing, `Z`, `+05:30`, `-0800`, `+05` or a zone name.
fn parse_zone(text: &str) -> Option<(Option<i32>, Option<String>)> {
    if text.is_empty() {
        return Some((None, None));
    }
    if text.eq_ignore_ascii_case("z") {
        return Some((Some(0), None));
    }
    if let Some(first) = text.chars().next()
        && (first == '+' || first == '-')
    {
        let digits: String = text[1..].chars().filter(|ch| *ch != ':').collect();
        if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let (hours, minutes): (i32, i32) = match digits.len() {
            2 => (digits.parse().ok()?, 0),
            4 => (digits[..2].parse().ok()?, digits[2..].parse().ok()?),
            _ => return None,
        };
        if hours > 23 || minutes > 59 {
            return None;
        }
        let total = hours * 60 + minutes;
        return Some((Some(if first == '-' { -total } else { total }), None));
    }
    if text.len() <= 5 && text.chars().all(|ch| ch.is_ascii_alphabetic()) {
        let upper = text.to_ascii_uppercase();
        if matches!(upper.as_str(), "AM" | "PM") {
            return None;
        }
        let offset = matches!(upper.as_str(), "UTC" | "GMT").then_some(0);
        return Some((offset, Some(upper)));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{MomentPattern, parse_temporal};

    fn fmt(pattern: &str, text: &str) -> String {
        MomentPattern::parse(pattern).unwrap().format(&parse_temporal(text).unwrap()).unwrap()
    }

    #[test]
    fn date_tokens_cover_year_month_and_day() {
        assert_eq!(fmt("YYYY-MM-DD", "2024-03-05"), "2024-03-05");
        assert_eq!(fmt("M/D/YY", "2024-03-05"), "3/5/24");
        assert_eq!(fmt("MMMM D, YYYY", "2024-03-05"), "March 5, 2024");
        assert_eq!(fmt("MMM Do", "2024-03-22"), "Mar 22nd");
        assert_eq!(fmt("Q", "2024-11-02"), "4");
        assert_eq!(fmt("DDD DDDD", "2024-03-01"), "61 061");
    }

    #[test]
    fn weekday_and_week_tokens() {
        assert_eq!(fmt("dddd ddd dd d E", "2024-03-05"), "Tuesday Tue Tu 2 2");
        assert_eq!(fmt("dddd E", "2024-03-10"), "Sunday 7");
        assert_eq!(fmt("GGGG-[W]WW", "2021-01-03"), "2020-W53");
        assert_eq!(fmt("W", "2024-12-30"), "1");
    }

    #[test]
    fn time_tokens_cover_both_clocks() {
        assert_eq!(fmt("HH:mm:ss", "2024-03-05 14:07:09"), "14:07:09");
        assert_eq!(fmt("h:mm A", "2024-03-05 14:07:09"), "2:07 PM");
        assert_eq!(fmt("h:mm a", "2024-03-05 00:07:09"), "12:07 am");
        assert_eq!(fmt("kk", "2024-03-05 00:07"), "24");
        assert_eq!(fmt("ss.SSS", "12:30:45.5"), "45.500");
    }

    #[test]
    fn brackets_escape_text_and_unknown_characters_are_literal() {
        assert_eq!(fmt("[Year] YYYY", "2024-03-05"), "Year 2024");
        assert_eq!(fmt("YYYY/MM/DD @ HH:mm", "2024-03-05 08:09"), "2024/03/05 @ 08:09");
    }

    #[test]
    fn timezone_tokens_show_only_what_the_value_carries() {
        assert_eq!(fmt("HH:mm Z", "2024-03-05 08:09:10+05:30"), "08:09 +05:30");
        assert_eq!(fmt("HH:mm ZZ", "2024-03-05T08:09:10-0800"), "08:09 -0800");
        assert_eq!(fmt("HH:mm z", "2024-03-05 08:09:10Z"), "08:09 UTC");
        assert_eq!(fmt("HH:mm z", "2024-03-05 08:09:10 EST"), "08:09 EST");
        assert_eq!(fmt("HH:mm [Z=]Z", "2024-03-05 08:09:10"), "08:09 Z=");
    }

    #[test]
    fn unix_tokens_use_the_offset_when_present() {
        assert_eq!(fmt("X", "1970-01-02 00:00:00"), "86400");
        assert_eq!(fmt("X", "1970-01-02 01:00:00+01:00"), "86400");
        assert_eq!(fmt("x", "1970-01-01 00:00:01.250"), "1250");
    }

    #[test]
    fn date_only_values_use_midnight_for_time_tokens() {
        assert_eq!(fmt("YYYY-MM-DD HH:mm:ss", "2024-03-05"), "2024-03-05 00:00:00");
    }

    #[test]
    fn a_time_only_value_cannot_supply_date_tokens() {
        let parts = parse_temporal("12:30:00").unwrap();
        assert!(MomentPattern::parse("YYYY HH").unwrap().format(&parts).is_none());
        assert_eq!(MomentPattern::parse("HH:mm").unwrap().format(&parts).as_deref(), Some("12:30"));
    }

    #[test]
    fn localized_tokens_follow_the_locale_but_always_produce_text() {
        let parts = parse_temporal("2024-03-05 14:07:09").unwrap();
        for token in ["L", "LT", "LTS", "LL", "LLL", "LLLL"] {
            let text = MomentPattern::parse(token).unwrap().format(&parts).unwrap();
            assert!(!text.is_empty(), "{token}");
        }
        assert_eq!(fmt("LL", "2024-03-05"), "March 5, 2024");
    }

    #[test]
    fn the_current_date_uses_the_pattern_or_falls_back_to_the_default() {
        let year = super::current_date_text(Some("YYYY"));
        assert_eq!(year.len(), 4);
        assert!(year.chars().all(|ch| ch.is_ascii_digit()));
        let default = super::current_date_text(None);
        assert_eq!(default.len(), "YYYY-MM-DD HH:mm".len());
        assert_eq!(super::current_date_text(Some("[oops")).len(), default.len());
    }

    #[test]
    fn the_reference_lists_every_token_the_parser_accepts() {
        for token in super::TOKENS {
            assert!(
                super::TOKEN_DOCS.iter().any(|doc| doc.token == *token),
                "token {token} is accepted by patterns but missing from the reference"
            );
        }
        for doc in super::TOKEN_DOCS {
            assert!(
                doc.token == super::LITERAL_TOKEN || super::TOKENS.contains(&doc.token),
                "{} is in the reference but is not a token",
                doc.token
            );
        }
        let mut seen = std::collections::HashSet::new();
        assert!(super::TOKEN_DOCS.iter().all(|doc| seen.insert(doc.token)), "a token is listed twice");
    }

    #[test]
    fn reference_examples_are_what_the_formatter_writes() {
        let example = super::token_example;
        assert_eq!(example("YYYY"), "2024");
        assert_eq!(example("MM"), "03");
        assert_eq!(example("Do"), "5th");
        assert_eq!(example("dddd"), "Tuesday");
        assert_eq!(example("HH"), "14");
        assert_eq!(example("hh"), "02");
        assert_eq!(example("A"), "PM");
        assert_eq!(example("SSS"), "123");
        assert_eq!(example("Z"), "+02:00");
        assert_eq!(example("ZZ"), "+0200");
        assert_eq!(example("z"), "EET");
        assert_eq!(example("X"), "1709640429");
        assert_eq!(example("LL"), "March 5, 2024");
        assert_eq!(example(super::LITERAL_TOKEN), "text");
        // Every example is something, so no row in the table is blank.
        for doc in super::TOKEN_DOCS {
            assert!(!example(doc.token).is_empty(), "{} has no example", doc.token);
        }
    }

    #[test]
    fn every_built_in_date_pattern_is_a_valid_pattern() {
        use crate::formatting::{DATE_PRESETS, DATE_TIME_PRESETS, TIME_PRESETS};
        let built_in = [super::DEFAULT_CURRENT_DATE_PATTERN]
            .into_iter()
            .chain(DATE_PRESETS.iter().copied())
            .chain(TIME_PRESETS.iter().copied())
            .chain(DATE_TIME_PRESETS.iter().copied());
        for pattern in built_in {
            let parsed = MomentPattern::parse(pattern);
            assert!(parsed.is_ok(), "built-in pattern {pattern:?} is not valid: {parsed:?}");
            let text = parsed.unwrap().format(&super::example_moment()).unwrap_or_default();
            assert!(!text.is_empty(), "built-in pattern {pattern:?} writes nothing");
            // Old strftime-style characters would be written out as they are.
            assert!(!pattern.contains('%'), "built-in pattern {pattern:?} is in the old style");
        }
    }

    #[test]
    fn invalid_patterns_are_rejected() {
        // Only a blank pattern (judged after trimming) or an unclosed bracket is refused.
        for pattern in ["", "   ", "\t", "YYYY [oops"] {
            assert!(MomentPattern::parse(pattern).is_err(), "{pattern:?}");
        }
    }

    #[test]
    fn a_pattern_does_not_need_any_token() {
        for pattern in ["---", "[only literal]", "asdf", " 90 ", "[asdf]"] {
            assert!(MomentPattern::parse(pattern).is_ok(), "{pattern:?}");
        }
    }

    #[test]
    fn input_text_is_validated() {
        for text in ["", "2024-13-01", "2024-02-30", "2024-03-05 25:00", "2024-03-05 10:61", "10", "abc", "2024-03-05 10:00 +99:00"] {
            assert!(parse_temporal(text).is_none(), "{text:?}");
        }
        assert!(parse_temporal("2024-02-29").is_some());
        assert!(parse_temporal("2023-02-29").is_none());
    }

    #[test]
    fn am_and_pm_are_read_and_are_not_zones() {
        for (text, expected) in [
            ("03:20 PM", "15:20:00"),
            ("3:20pm", "15:20:00"),
            ("03:20 am", "03:20:00"),
            ("12:00 AM", "00:00:00"),
            ("12:00 PM", "12:00:00"),
            ("11:59:58.123 PM", "23:59:58"),
        ] {
            assert_eq!(fmt("HH:mm:ss", text), expected, "{text}");
            assert_eq!(parse_temporal(text).unwrap().zone_name, None, "{text}");
        }
        assert_eq!(fmt("hh:mm:ss A", "03:20 PM"), "03:20:00 PM");
        assert_eq!(fmt("YYYY-MM-DD HH:mm", "2026-01-05 03:20 PM"), "2026-01-05 15:20");
        assert_eq!(fmt("YYYY-MM-DD HH:mm", "2026-01-05T12:20AM"), "2026-01-05 00:20");
        assert_eq!(fmt("HH:mm Z", "03:20 PM +05:30"), "15:20 +05:30");
        assert_eq!(fmt("HH:mm z", "03:20 PM EST"), "15:20 EST");
        assert_eq!(fmt("HH:mm z", "03:20 AMT"), "03:20 AMT");
        for text in ["00:20 PM", "13:20 PM", "15:20 am", "2026-01-05 15:20 PM", "03:20 PM AM", "03:20 PM é"] {
            assert!(parse_temporal(text).is_none(), "{text}");
        }
    }

    /// Every pattern and moment in the checks is written as Moment.js does, in every language.
    #[test]
    fn languages_write_what_moment_js_writes() {
        #[derive(serde::Deserialize)]
        struct Checks {
            patterns: Vec<String>,
            moments: Vec<(i32, u32, u32, u32, u32, u32)>,
            checksums: std::collections::HashMap<String, String>,
        }
        let checks: Checks = serde_json::from_str(include_str!("languages/checks.json")).unwrap();
        let patterns: Vec<_> = checks.patterns.iter().map(|pattern| MomentPattern::parse(pattern).unwrap()).collect();
        let languages = crate::formatting::languages::all();
        assert_eq!(checks.checksums.len(), languages.len());
        let mut written = String::new();
        let mut wrong = Vec::new();
        for language in languages {
            let mut lines = Vec::new();
            for &(year, month, day, hour, minute, second) in &checks.moments {
                let parts = super::DateTimeParts { year, month, day, hour, minute, second, ..super::example_moment() };
                lines.extend(patterns.iter().map(|pattern| pattern.format_in(&parts, Some(language)).unwrap()));
            }
            let checksum = lines.join("\n").bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
            });
            if checks.checksums[&language.code] != format!("{checksum:016x}") {
                wrong.push(&language.code);
            }
            for (index, line) in lines.iter().enumerate() {
                written += &format!("{}\t{}\t{line}\n", language.code, checks.patterns[index % checks.patterns.len()]);
            }
        }
        // To see the differences, compare this with the third file of tools/languages/generate.js.
        if let Ok(path) = std::env::var("LANGUAGE_TEXTS") {
            std::fs::write(path, written).unwrap();
        }
        assert!(wrong.is_empty(), "different from Moment.js: {wrong:?}");
    }

    #[test]
    fn region_and_short_tokens() {
        let language = |code| crate::formatting::languages::find(code);
        let parts = parse_temporal("2026-12-29 15:55:00").unwrap();
        for (code, pattern, text) in [
            ("en-US", "w ww wo gg gggg e", "1 01 1st 27 2027 2"),
            ("de", "w gggg e", "53 2026 1"),
            ("en-US", "l | ll | lll | llll", "12/29/2026 | Dec 29, 2026 | Dec 29, 2026 3:55 PM | Tue, Dec 29, 2026 3:55 PM"),
            ("de", "LL", "29. Dezember 2026"),
            ("ru", "MMMM, D MMMM", "декабря, 29 декабря"),
            ("ru", "MMMM", "декабрь"),
        ] {
            assert_eq!(MomentPattern::parse(pattern).unwrap().format_in(&parts, language(code)).as_deref(), Some(text), "{code} {pattern}");
        }
        assert!(MomentPattern::parse("D MMM").unwrap().needs_language());
        assert!(MomentPattern::parse("h:mm A").unwrap().needs_language());
        assert!(!MomentPattern::parse("YYYY-MM-DD[T]HH:mm:ssZ [week] W").unwrap().needs_language());
    }

    /// Cases in which a comparison with Moment.js found differences.
    #[test]
    fn plain_text_and_brackets_are_taken_as_in_moment_js() {
        let write = |code, pattern: &str| {
            let parts = parse_temporal("2026-12-29 11:55:00").unwrap();
            MomentPattern::parse(pattern).unwrap().format_in(&parts, crate::formatting::languages::find(code)).unwrap()
        };
        for (code, pattern, text) in [
            // A name has another form after a day, but not with letters between them that are not in brackets.
            ("hr", "D MMMM", "29 prosinca"),
            ("hr", "D [od] MMMM", "29 od prosinca"),
            ("hr", "DTMMMM", "29Tprosinac"),
            ("uk", "[у] dddd", "у вівторок"),
            // In Greek only a day before the first name counts.
            ("el", "D MMMM", "29 Δεκεμβρίου"),
            ("el", "MMMM D MMMM", "Δεκέμβριος 29 Δεκέμβριος"),
            ("en-US", "[]h]", "]h"),
            ("en-US", "[]h[]", "11"),
            ("en-US", "[a] h] [b] h", "a] h b 11"),
            ("en-US", "[[]h[]]", "[11]"),
        ] {
            assert_eq!(write(code, pattern), text, "{code} {pattern}");
        }
    }

    /// The text of a pattern can be read as a pattern again.
    #[test]
    fn literal_text_stays_as_it_is() {
        let parts = parse_temporal("2026-12-29 11:55:00").unwrap();
        for text in ["at", " at ", "]", "[", "a]b", "a[b]c", "[YYYY]", "] a [", " - ", "a] ]", "[[", "]["] {
            let pattern = format!("{}YYYY{}D{}", super::literal_text(text), super::literal_text(text), super::literal_text(text));
            let written = MomentPattern::parse(&pattern).unwrap().format(&parts).unwrap();
            assert_eq!(written, format!("{text}2026{text}29{text}"), "{pattern}");
        }
    }
}
