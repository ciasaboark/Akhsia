//! Durations: parsing of clock, ISO 8601 and numeric text, and template based formatting.

use serde::{Deserialize, Serialize};

use super::number_template::Decimal;

/// What a plain number in a duration column counts.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum DurationUnit {
    Milliseconds,
    #[default]
    Seconds,
    Minutes,
    Hours,
    Days,
}

impl DurationUnit {
    /// Every unit, in the order shown to the user.
    pub(crate) const ALL: [DurationUnit; 5] = [Self::Milliseconds, Self::Seconds, Self::Minutes, Self::Hours, Self::Days];

    /// Length of one unit in milliseconds.
    pub(crate) fn millis(self) -> i128 {
        match self {
            Self::Milliseconds => 1,
            Self::Seconds => MS_SECOND,
            Self::Minutes => MS_MINUTE,
            Self::Hours => MS_HOUR,
            Self::Days => MS_DAY,
        }
    }

    /// The name shown in settings.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Milliseconds => "Milliseconds",
            Self::Seconds => "Seconds",
            Self::Minutes => "Minutes",
            Self::Hours => "Hours",
            Self::Days => "Days",
        }
    }
}

const MS_SECOND: i128 = 1000;
const MS_MINUTE: i128 = 60 * MS_SECOND;
const MS_HOUR: i128 = 60 * MS_MINUTE;
const MS_DAY: i128 = 24 * MS_HOUR;

/// How a duration was written, which decides whether a column can be inferred as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DurationShape {
    /// A plain number.
    Plain,
    /// `H:MM[:SS]`.
    Clock,
    /// `N days H:MM:SS` or ISO 8601.
    Explicit,
}

/// A parsed duration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ParsedDuration {
    pub(crate) millis: i128,
    pub(crate) shape: DurationShape,
}

/// Parses duration text. Plain numbers count `unit`.
pub(crate) fn parse_duration(text: &str, unit: DurationUnit) -> Option<ParsedDuration> {
    let text = text.trim();
    let (negative, body) = match text.strip_prefix('-') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let (millis, shape) = if body.starts_with(['P', 'p']) {
        (parse_iso(&body[1..])?, DurationShape::Explicit)
    } else if let Some((days, clock)) = split_days(body) {
        (days * MS_DAY + parse_clock(clock)?, DurationShape::Explicit)
    } else if body.contains(':') {
        (parse_clock(body)?, DurationShape::Clock)
    } else {
        (decimal_millis(&Decimal::parse(body)?, unit.millis()), DurationShape::Plain)
    };
    Some(ParsedDuration { millis: if negative { -millis } else { millis }, shape })
}

/// Splits `1 day 02:03:04` into the day count and the clock text.
fn split_days(body: &str) -> Option<(i128, &str)> {
    let (count, rest) = body.split_once(char::is_whitespace)?;
    let days: i128 = count.parse().ok()?;
    let rest = rest.trim_start();
    let after = ["days", "day", "d"].iter().find_map(|word| rest.strip_prefix(word))?;
    Some((days, after.trim_start()))
}

/// Parses `H+:MM[:SS[.fff]]`.
fn parse_clock(text: &str) -> Option<i128> {
    let parts: Vec<&str> = text.split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    let hours: i128 = digits(parts[0])?.parse().ok()?;
    let minutes = two_digits(parts[1])?;
    let mut millis = hours * MS_HOUR + minutes * MS_MINUTE;
    if let Some(seconds) = parts.get(2) {
        let (whole, fraction) = seconds.split_once('.').unwrap_or((seconds, ""));
        let whole = two_digits(whole)?;
        if !fraction.is_empty() && digits(fraction).is_none() {
            return None;
        }
        let fraction: String = fraction.chars().take(3).collect();
        let fraction: i128 = format!("{fraction:0<3}").parse().ok()?;
        millis += whole * MS_SECOND + fraction;
    }
    Some(millis)
}

/// Parses the part of an ISO 8601 duration after the `P`.
fn parse_iso(text: &str) -> Option<i128> {
    let (date_part, time_part) = match text.find(['T', 't']) {
        Some(index) => (&text[..index], Some(&text[index + 1..])),
        None => (text, None),
    };
    let mut total = 0;
    let mut any = false;
    let mut take = |part: &str, units: &[(char, i128)]| -> Option<()> {
        let mut rest = part;
        let mut last_rank = None;
        while !rest.is_empty() {
            let end = rest.find(|ch: char| ch.is_ascii_alphabetic())?;
            let number = Decimal::parse(&rest[..end])?;
            let designator = rest[end..].chars().next()?.to_ascii_uppercase();
            let rank = units.iter().position(|(unit, _)| *unit == designator)?;
            if last_rank.is_some_and(|last| rank <= last) {
                return None;
            }
            last_rank = Some(rank);
            total += decimal_millis(&number, units[rank].1);
            any = true;
            rest = &rest[end + 1..];
        }
        Some(())
    };
    take(date_part, &[('D', MS_DAY)])?;
    if let Some(time_part) = time_part {
        take(time_part, &[('H', MS_HOUR), ('M', MS_MINUTE), ('S', MS_SECOND)])?;
    }
    any.then_some(total)
}

fn digits(text: &str) -> Option<&str> {
    (!text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())).then_some(text)
}

fn two_digits(text: &str) -> Option<i128> {
    let value: i128 = (text.len() == 2).then(|| digits(text)).flatten()?.parse().ok()?;
    (value < 60).then_some(value)
}

/// Converts a non-negative or negative decimal count of units to milliseconds, rounding half up.
fn decimal_millis(value: &Decimal, unit_millis: i128) -> i128 {
    let whole: i128 = value.int.parse().unwrap_or(i128::MAX / (unit_millis * 2));
    let fraction = i128::from(value.fraction_nanos());
    let millis = whole * unit_millis + (fraction * unit_millis + 500_000_000) / 1_000_000_000;
    if value.negative { -millis } else { millis }
}

/// Which pieces of a duration a template shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Days,
    Hours,
    Minutes,
    Seconds,
    Millis,
}

impl Part {
    fn millis(self) -> i128 {
        match self {
            Self::Days => MS_DAY,
            Self::Hours => MS_HOUR,
            Self::Minutes => MS_MINUTE,
            Self::Seconds => MS_SECOND,
            Self::Millis => 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece {
    Literal(String),
    Unit { part: Part, width: usize },
}

/// A compiled duration template such as `hh:mm:ss`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DurationTemplate {
    pieces: Vec<Piece>,
}

/// Templates offered in the preset list.
pub(crate) const DURATION_PRESETS: &[&str] = &["h:mm:ss", "hh:mm:ss", "d[d] h[h] m[m]"];

impl DurationTemplate {
    /// Compiles a template, returning a short reason when it is not valid.
    pub(crate) fn parse(template: &str) -> Result<Self, String> {
        const TOKENS: &[(&str, Part, usize)] = &[
            ("SSS", Part::Millis, 3),
            ("hh", Part::Hours, 2),
            ("h", Part::Hours, 1),
            ("mm", Part::Minutes, 2),
            ("m", Part::Minutes, 1),
            ("ss", Part::Seconds, 2),
            ("s", Part::Seconds, 1),
            ("d", Part::Days, 1),
        ];
        let mut pieces = Vec::new();
        let mut literal = String::new();
        let mut rest = template;
        while !rest.is_empty() {
            if let Some(inner) = rest.strip_prefix('[') {
                let end = inner.find(']').ok_or("a [ has no closing ]")?;
                literal.push_str(&inner[..end]);
                rest = &inner[end + 1..];
            } else if let Some((token, part, width)) = TOKENS.iter().find(|(token, _, _)| rest.starts_with(token)) {
                if !literal.is_empty() {
                    pieces.push(Piece::Literal(std::mem::take(&mut literal)));
                }
                if pieces.iter().any(|piece| matches!(piece, Piece::Unit { part: seen, .. } if seen == part)) {
                    return Err("each unit can appear only once".to_string());
                }
                pieces.push(Piece::Unit { part: *part, width: *width });
                rest = &rest[token.len()..];
            } else {
                let ch = rest.chars().next().unwrap_or(' ');
                literal.push(ch);
                rest = &rest[ch.len_utf8()..];
            }
        }
        if !literal.is_empty() {
            pieces.push(Piece::Literal(literal));
        }
        if !pieces.iter().any(|piece| matches!(piece, Piece::Unit { .. })) {
            return Err("the template needs at least one of d, h, m, s or SSS".to_string());
        }
        Ok(Self { pieces })
    }

    /// Formats a length of time. The largest unit shown takes all the overflow.
    pub(crate) fn format(&self, millis: i128) -> String {
        let parts: Vec<Part> = self
            .pieces
            .iter()
            .filter_map(|piece| match piece {
                Piece::Unit { part, .. } => Some(*part),
                Piece::Literal(_) => None,
            })
            .collect();
        let smallest = parts.iter().map(|part| part.millis()).min().unwrap_or(1);
        let magnitude = (millis.abs() + smallest / 2) / smallest * smallest;
        let mut remaining = magnitude;
        let mut values: Vec<(Part, i128)> = Vec::new();
        let mut ordered = parts.clone();
        ordered.sort_by_key(|part| std::cmp::Reverse(part.millis()));
        for part in ordered {
            values.push((part, remaining / part.millis()));
            remaining %= part.millis();
        }
        let mut output = String::new();
        if millis < 0 && magnitude != 0 {
            output.push('-');
        }
        for piece in &self.pieces {
            match piece {
                Piece::Literal(text) => output.push_str(text),
                Piece::Unit { part, width } => {
                    let value = values.iter().find(|(candidate, _)| candidate == part).map_or(0, |(_, value)| *value);
                    output.push_str(&format!("{value:0width$}"));
                }
            }
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::{DURATION_PRESETS, DurationShape, DurationTemplate, DurationUnit, parse_duration};

    fn ms(text: &str) -> i128 {
        parse_duration(text, DurationUnit::Seconds).unwrap().millis
    }

    fn fmt(template: &str, text: &str) -> String {
        DurationTemplate::parse(template).unwrap().format(ms(text))
    }

    #[test]
    fn clock_text_may_exceed_a_day() {
        assert_eq!(ms("36:05:00"), 36 * 3_600_000 + 5 * 60_000);
        assert_eq!(ms("00:00:01.5"), 1500);
        assert_eq!(ms("-1:30"), -90 * 60_000);
        assert_eq!(parse_duration("36:05:00", DurationUnit::Seconds).unwrap().shape, DurationShape::Clock);
    }

    #[test]
    fn day_and_iso_forms_are_parsed() {
        assert_eq!(ms("1 day 02:03:04"), 93_784_000);
        assert_eq!(ms("2 days 00:00:00"), 172_800_000);
        assert_eq!(ms("PT36H5M"), 36 * 3_600_000 + 5 * 60_000);
        assert_eq!(ms("P1DT2H"), 26 * 3_600_000);
        assert_eq!(ms("PT1.5S"), 1500);
        assert_eq!(ms("-PT1M"), -60_000);
        assert_eq!(parse_duration("PT1M", DurationUnit::Seconds).unwrap().shape, DurationShape::Explicit);
    }

    #[test]
    fn plain_numbers_use_the_chosen_unit() {
        assert_eq!(parse_duration("90", DurationUnit::Seconds).unwrap().millis, 90_000);
        assert_eq!(parse_duration("90", DurationUnit::Minutes).unwrap().millis, 5_400_000);
        assert_eq!(parse_duration("1.5", DurationUnit::Hours).unwrap().millis, 5_400_000);
        assert_eq!(parse_duration("250", DurationUnit::Milliseconds).unwrap().millis, 250);
        assert_eq!(parse_duration("2", DurationUnit::Days).unwrap().millis, 172_800_000);
    }

    #[test]
    fn bad_text_is_not_a_duration() {
        for text in ["", "abc", "12:5", "12:75", "1:2:3:4", "PT", "P1H", "PT5M1H", "1 week 00:00"] {
            assert!(parse_duration(text, DurationUnit::Seconds).is_none(), "{text:?}");
        }
    }

    #[test]
    fn the_largest_unit_absorbs_the_overflow() {
        assert_eq!(fmt("hh:mm:ss", "36:05:00"), "36:05:00");
        assert_eq!(fmt("h:mm:ss", "0:05:07"), "0:05:07");
        assert_eq!(fmt("d[d] hh:mm", "36:05:00"), "1d 12:05");
        assert_eq!(fmt("m[ min]", "02:30:00"), "150 min");
        assert_eq!(fmt("d[d] h[h] m[m]", "50:30:00"), "2d 2h 30m");
    }

    #[test]
    fn rounding_goes_to_the_smallest_unit_shown() {
        assert_eq!(fmt("hh:mm", "01:29:30"), "01:30");
        assert_eq!(fmt("hh:mm", "01:29:29"), "01:29");
        assert_eq!(fmt("ss.SSS", "00:00:01.5"), "01.500");
    }

    #[test]
    fn negative_durations_get_a_leading_minus() {
        assert_eq!(fmt("hh:mm:ss", "-01:00:00"), "-01:00:00");
        assert_eq!(fmt("hh:mm", "-00:00:10"), "00:00");
    }

    #[test]
    fn presets_and_invalid_templates() {
        for preset in DURATION_PRESETS {
            assert!(DurationTemplate::parse(preset).is_ok(), "{preset}");
        }
        for template in ["", "abc", "hh:hh", "[oops", "---"] {
            assert!(DurationTemplate::parse(template).is_err(), "{template:?}");
        }
    }
}
