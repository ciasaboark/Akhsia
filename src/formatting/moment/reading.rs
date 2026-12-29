//! Reads text that was written with a Moment pattern back into a date and time.

use relm4::gtk::glib;

use super::{
    DateTimeParts, MomentPattern, Piece, compile, day_of_year, days_from_civil, days_in_month, iso_week, locale_text, month_name,
    now_parts, ordinal, weekday_index, weekday_name, without_seconds,
};

/// Why a text could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReadError {
    /// It does not have the form of the pattern.
    Form,
    /// It has the form, but there is no such date or time, such as February 30.
    Value,
}

/// What the tokens of a text say. Anything can be missing.
#[derive(Clone, Debug, Default)]
struct Found {
    year: Option<i64>,
    short_year: Option<i64>,
    quarter: Option<i64>,
    month: Option<i64>,
    day: Option<i64>,
    day_of_year: Option<i64>,
    /// From 0, Sunday.
    weekday: Option<i64>,
    week: Option<i64>,
    week_year: Option<i64>,
    short_week_year: Option<i64>,
    hour: Option<i64>,
    hour12: Option<i64>,
    afternoon: Option<bool>,
    minute: Option<i64>,
    second: Option<i64>,
    millis: Option<i64>,
    offset: Option<i32>,
    zone: Option<String>,
    unix_millis: Option<i64>,
}

/// One way to read a token at the start of a text: how long it is, its proper spelling, and what it says.
type Reading = (usize, String, Box<dyn Fn(&mut Found) -> bool>);

/// Sets a value, unless another token already said something else.
fn agree<T: PartialEq>(slot: &mut Option<T>, value: T) -> bool {
    match slot {
        Some(known) => *known == value,
        None => {
            *slot = Some(value);
            true
        }
    }
}

impl MomentPattern {
    /// Reads `text`, which must be the whole of a value written with this pattern, and returns it with its proper
    /// spelling: names and AM/PM may be typed in any case. What the pattern does not say comes from `base` when it is a
    /// larger unit than one that it does say, and is the start of that otherwise.
    pub(crate) fn read(&self, text: &str, base: &DateTimeParts) -> Result<(DateTimeParts, String), ReadError> {
        let pieces = self.readable_pieces().ok_or(ReadError::Form)?;
        let mut has_form = false;
        read_pieces(&pieces, text, &Found::default(), String::new(), base, &mut has_form)
            .ok_or(if has_form { ReadError::Value } else { ReadError::Form })
    }

    /// The pieces with the tokens for the locale's own formats replaced by what those consist of. `None` when that cannot
    /// be told.
    pub(crate) fn readable_pieces(&self) -> Option<Vec<Piece>> {
        let mut pieces = Vec::new();
        for piece in &self.pieces {
            match piece {
                Piece::Token(token @ ("L" | "LT" | "LTS")) => pieces.extend(locale_pieces(token)?),
                piece => pieces.push(piece.clone()),
            }
        }
        Some(pieces)
    }
}

fn read_pieces(
    pieces: &[Piece],
    rest: &str,
    found: &Found,
    spelled: String,
    base: &DateTimeParts,
    has_form: &mut bool,
) -> Option<(DateTimeParts, String)> {
    let Some((piece, pieces)) = pieces.split_first() else {
        if !rest.is_empty() {
            return None;
        }
        *has_form = true;
        return Some((resolve(found, base)?, spelled));
    };
    match piece {
        Piece::Literal(literal) => read_pieces(pieces, rest.strip_prefix(literal.as_str())?, found, spelled + literal, base, has_form),
        Piece::Token(token) => readings(token, rest).into_iter().find_map(|(length, proper, say)| {
            let mut found = found.clone();
            if !say(&mut found) {
                // Two tokens for the same thing that say something different.
                *has_form = true;
                return None;
            }
            read_pieces(pieces, &rest[length..], &found, format!("{spelled}{proper}"), base, has_form)
        }),
    }
}

/// A number at the start of `rest`, in every number of digits that is allowed.
fn numbers(rest: &str, digits: std::ops::RangeInclusive<usize>, say: fn(&mut Found, i64) -> bool) -> Vec<Reading> {
    digits
        .rev()
        .filter_map(|length| {
            let text = rest.get(..length)?;
            let number: i64 = text.bytes().all(|byte| byte.is_ascii_digit()).then(|| text.parse().ok())??;
            Some((length, text.to_string(), Box::new(move |found: &mut Found| say(found, number)) as Box<dyn Fn(&mut Found) -> bool>))
        })
        .collect()
}

/// Like `numbers`, for a number with an English ordinal, such as 1st.
fn ordinals(rest: &str, digits: std::ops::RangeInclusive<usize>, say: fn(&mut Found, i64) -> bool) -> Vec<Reading> {
    numbers(rest, digits, say)
        .into_iter()
        .filter_map(|(_, digits, say)| {
            let proper = ordinal(digits.parse().ok()?);
            Some((same_text(rest, &proper)?, proper, say))
        })
        .collect()
}

/// Names at the start of `rest`, the longest first. What they say is their place in the list.
fn names(rest: &str, names: Vec<String>, say: fn(&mut Found, i64) -> bool) -> Vec<Reading> {
    let mut readings: Vec<Reading> = (0i64..)
        .zip(names)
        .filter(|(_, name)| !name.is_empty())
        .filter_map(|(index, name)| Some((same_text(rest, &name)?, name, Box::new(move |found: &mut Found| say(found, index)) as _)))
        .collect();
    readings.sort_by_key(|(length, ..)| std::cmp::Reverse(*length));
    readings
}

/// The length of `expected` at the start of `text`, in any mix of upper and lower case.
fn same_text(text: &str, expected: &str) -> Option<usize> {
    let mut characters = text.chars();
    for character in expected.chars() {
        if !characters.next()?.to_lowercase().eq(character.to_lowercase()) {
            return None;
        }
    }
    Some(text.len() - characters.as_str().len())
}

/// Every way to read a token at the start of `rest`.
fn readings(token: &str, rest: &str) -> Vec<Reading> {
    let month_names = |short| (1..=12).map(|month| month_name(&DateTimeParts { month, ..any_moment() }, short)).collect::<Vec<_>>();
    // 2023-01-01 was a Sunday.
    let weekday_names = |short| {
        (1..=7).map(|day| weekday_name(&DateTimeParts { year: 2023, month: 1, day, ..any_moment() }, short)).collect::<Vec<_>>()
    };
    match token {
        "YYYY" => numbers(rest, 4..=4, |found, year| agree(&mut found.year, year)),
        "YY" => numbers(rest, 2..=2, |found, year| agree(&mut found.short_year, year)),
        "Q" => numbers(rest, 1..=1, |found, quarter| agree(&mut found.quarter, quarter)),
        "Qo" => ordinals(rest, 1..=1, |found, quarter| agree(&mut found.quarter, quarter)),
        "M" => numbers(rest, 1..=2, |found, month| agree(&mut found.month, month)),
        "MM" => numbers(rest, 2..=2, |found, month| agree(&mut found.month, month)),
        "Mo" => ordinals(rest, 1..=2, |found, month| agree(&mut found.month, month)),
        "MMM" => names(rest, month_names(true), |found, index| agree(&mut found.month, index + 1)),
        "MMMM" => names(rest, month_names(false), |found, index| agree(&mut found.month, index + 1)),
        "D" => numbers(rest, 1..=2, |found, day| agree(&mut found.day, day)),
        "DD" => numbers(rest, 2..=2, |found, day| agree(&mut found.day, day)),
        "Do" => ordinals(rest, 1..=2, |found, day| agree(&mut found.day, day)),
        "DDD" => numbers(rest, 1..=3, |found, day| agree(&mut found.day_of_year, day)),
        "DDDD" => numbers(rest, 3..=3, |found, day| agree(&mut found.day_of_year, day)),
        "DDDo" => ordinals(rest, 1..=3, |found, day| agree(&mut found.day_of_year, day)),
        "d" => numbers(rest, 1..=1, |found, day| day < 7 && agree(&mut found.weekday, day)),
        "do" => ordinals(rest, 1..=1, |found, day| day < 7 && agree(&mut found.weekday, day)),
        "E" => numbers(rest, 1..=1, |found, day| (1..=7).contains(&day) && agree(&mut found.weekday, day % 7)),
        "dd" => names(
            rest,
            weekday_names(true).iter().map(|name| name.chars().take(2).collect()).collect(),
            |found, index| agree(&mut found.weekday, index),
        ),
        "ddd" => names(rest, weekday_names(true), |found, index| agree(&mut found.weekday, index)),
        "dddd" => names(rest, weekday_names(false), |found, index| agree(&mut found.weekday, index)),
        "W" => numbers(rest, 1..=2, |found, week| agree(&mut found.week, week)),
        "WW" => numbers(rest, 2..=2, |found, week| agree(&mut found.week, week)),
        "Wo" => ordinals(rest, 1..=2, |found, week| agree(&mut found.week, week)),
        "GGGG" => numbers(rest, 4..=4, |found, year| agree(&mut found.week_year, year)),
        "GG" => numbers(rest, 2..=2, |found, year| agree(&mut found.short_week_year, year)),
        "H" => numbers(rest, 1..=2, |found, hour| hour < 24 && agree(&mut found.hour, hour)),
        "HH" => numbers(rest, 2..=2, |found, hour| hour < 24 && agree(&mut found.hour, hour)),
        "k" => numbers(rest, 1..=2, |found, hour| (1..=24).contains(&hour) && agree(&mut found.hour, hour % 24)),
        "kk" => numbers(rest, 2..=2, |found, hour| (1..=24).contains(&hour) && agree(&mut found.hour, hour % 24)),
        "h" => numbers(rest, 1..=2, |found, hour| (1..=12).contains(&hour) && agree(&mut found.hour12, hour)),
        "hh" => numbers(rest, 2..=2, |found, hour| (1..=12).contains(&hour) && agree(&mut found.hour12, hour)),
        "A" => names(rest, vec!["AM".into(), "PM".into()], |found, index| agree(&mut found.afternoon, index == 1)),
        "a" => names(rest, vec!["am".into(), "pm".into()], |found, index| agree(&mut found.afternoon, index == 1)),
        "m" => numbers(rest, 1..=2, |found, minute| minute < 60 && agree(&mut found.minute, minute)),
        "mm" => numbers(rest, 2..=2, |found, minute| minute < 60 && agree(&mut found.minute, minute)),
        "s" => numbers(rest, 1..=2, |found, second| second < 60 && agree(&mut found.second, second)),
        "ss" => numbers(rest, 2..=2, |found, second| second < 60 && agree(&mut found.second, second)),
        fraction if fraction.starts_with('S') => {
            let length = fraction.len();
            let digits = rest.get(..length).filter(|text| text.bytes().all(|byte| byte.is_ascii_digit()));
            digits
                .map(|text| {
                    let millis = format!("{text:0<3}")[..3].parse().unwrap_or(0);
                    (length, text.to_string(), Box::new(move |found: &mut Found| agree(&mut found.millis, millis)) as _)
                })
                .into_iter()
                .collect()
        }
        "Z" | "ZZ" => offset(rest, token == "Z").into_iter().collect(),
        "z" => (0..=rest.chars().take_while(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-')).count().min(6))
            .rev()
            .map(|length| {
                let name = rest[..length].to_string();
                (length, name.clone(), Box::new(move |found: &mut Found| agree(&mut found.zone, name.clone())) as _)
            })
            .collect(),
        "X" | "x" => {
            let scale = if token == "X" { 1000 } else { 1 };
            let sign = usize::from(rest.starts_with('-'));
            let length = sign + rest[sign..].bytes().take_while(u8::is_ascii_digit).count();
            (sign + 1..=length.min(16))
                .rev()
                .filter_map(|length| {
                    let millis = rest[..length].parse::<i64>().ok()?.checked_mul(scale)?;
                    Some((length, rest[..length].to_string(), Box::new(move |found: &mut Found| agree(&mut found.unix_millis, millis)) as _))
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

/// An offset from UTC, such as +05:30 or +0530.
fn offset(rest: &str, colon: bool) -> Option<Reading> {
    let length = if colon { 6 } else { 5 };
    let text = rest.get(..length)?;
    let sign = match text.as_bytes()[0] {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let digits = if colon { format!("{}{}", &text[1..3], text[3..].strip_prefix(':')?) } else { text[1..].to_string() };
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let (hours, minutes): (i32, i32) = (digits[..2].parse().ok()?, digits[2..].parse().ok()?);
    let offset = sign * (hours * 60 + minutes);
    Some((length, text.to_string(), Box::new(move |found| hours < 24 && minutes < 60 && agree(&mut found.offset, offset))))
}

/// Finds the date and time that a text says.
fn resolve(found: &Found, base: &DateTimeParts) -> Option<DateTimeParts> {
    if let Some(millis) = found.unix_millis {
        let utc = glib::DateTime::from_unix_utc(millis.div_euclid(1000)).ok()?;
        let moment = match found.offset {
            Some(offset) => utc.to_timezone(&glib::TimeZone::from_offset(offset * 60)).ok()?,
            None => utc.to_local().ok()?,
        };
        let mut parts = super::parts_of(&moment);
        parts.millis = millis.rem_euclid(1000) as u32;
        // The other tokens have to say the same.
        let hour = i64::from(parts.hour);
        let same = |said: Option<i64>, is: u32| said.is_none_or(|said| said == i64::from(is));
        let agrees = found.says((parts.year, parts.month, parts.day))
            && found.hour_of_day().is_none_or(|(said, exact)| if exact { said == hour } else { said % 12 == hour % 12 })
            && found.afternoon.is_none_or(|afternoon| afternoon == (hour >= 12))
            && same(found.minute, parts.minute)
            && same(found.second, parts.second);
        return agrees.then_some(parts);
    }
    let (year, month, day) = if base.has_date { find_date(found, base)? } else { (base.year, base.month, base.day) };
    let hour = match found.hour_of_day() {
        Some((hour, _)) if found.afternoon.is_some_and(|afternoon| afternoon != (hour >= 12)) => return None,
        Some((hour, _)) if found.hour12.is_some_and(|hour12| hour12 % 12 != hour % 12) => return None,
        Some((hour, _)) => hour as u32,
        None if found.afternoon.is_some() => if found.afternoon == Some(true) { 12 } else { 0 },
        None if !found.has_date() && (found.minute.is_some() || found.second.is_some() || found.millis.is_some()) => base.hour,
        None => 0,
    };
    let from_base = !found.has_date() && found.hour_of_day().is_none() && found.afternoon.is_none();
    let minute = match found.minute {
        Some(minute) => minute as u32,
        None if from_base && (found.second.is_some() || found.millis.is_some()) => base.minute,
        None => 0,
    };
    let second = match found.second {
        Some(second) => second as u32,
        None if from_base && found.minute.is_none() && found.millis.is_some() => base.second,
        None => 0,
    };
    let mut parts = DateTimeParts {
        year,
        month,
        day,
        hour,
        minute,
        second,
        millis: found.millis.unwrap_or(0) as u32,
        offset_minutes: None,
        zone_name: None,
        has_date: base.has_date,
        has_time: base.has_time,
    }
    .in_local_zone();
    if let Some(offset) = found.offset {
        if parts.offset_minutes != Some(offset) {
            parts.zone_name = None;
        }
        parts.offset_minutes = Some(offset);
    }
    if let Some(zone) = found.zone.clone() {
        parts.zone_name = Some(zone);
    }
    Some(parts)
}

impl Found {
    fn has_date(&self) -> bool {
        self.month.or(self.quarter).or(self.day).or(self.day_of_year).or(self.weekday).or(self.week).is_some() || self.has_year()
    }

    fn has_year(&self) -> bool {
        self.year.or(self.short_year).or(self.week_year).or(self.short_week_year).is_some()
    }

    /// The hour from 0 to 23, and whether it is certain. An hour on a 12-hour clock without AM or PM is before noon.
    fn hour_of_day(&self) -> Option<(i64, bool)> {
        match (self.hour, self.hour12) {
            (Some(hour), _) => Some((hour, true)),
            (None, Some(hour)) => Some((hour % 12 + if self.afternoon == Some(true) { 12 } else { 0 }, self.afternoon.is_some())),
            (None, None) => None,
        }
    }

    /// Whether everything that was said about the date is true of this one.
    fn says(&self, (year, month, day): (i32, u32, u32)) -> bool {
        let same = |said: Option<i64>, is: &dyn Fn() -> i64| said.is_none_or(|said| said == is());
        let week = || iso_week(year, month, day);
        same(self.year, &|| year.into())
            && same(self.short_year.map(full_year), &|| year.into())
            && same(self.quarter, &|| i64::from((month - 1) / 3 + 1))
            && same(self.month, &|| month.into())
            && same(self.day, &|| day.into())
            && same(self.day_of_year, &|| day_of_year(year, month, day).into())
            && same(self.weekday, &|| weekday_index(year, month, day).into())
            && same(self.week, &|| week().0.into())
            && same(self.week_year, &|| week().1.into())
            && same(self.short_week_year.map(full_year), &|| week().1.into())
    }
}

/// The year for two digits, as Moment.js takes them: 69 to 99 are in the last century.
fn full_year(short: i64) -> i64 {
    short + if short > 68 { 1900 } else { 2000 }
}

/// The date that was said. Of all that fit, this is the first day of it in the year, month or week nearest to `base`.
fn find_date(found: &Found, base: &DateTimeParts) -> Option<(i32, u32, u32)> {
    if !found.has_date() {
        return Some((base.year, base.month, base.day));
    }
    let days = |year: i32, month: u32| (1..=days_in_month(year, month)).map(move |day| (year, month, day));
    let fits = |date: &(i32, u32, u32)| found.says(*date);
    if found.has_year() || found.week.or(found.month).or(found.quarter).or(found.day_of_year).is_some() {
        // A week can belong to the year before or after the one that its days are in.
        let years: Vec<i32> = match found.year.or(found.short_year.map(full_year)) {
            Some(year) => vec![year as i32],
            None => {
                let near = found.week_year.or(found.short_week_year.map(full_year)).map_or(base.year, |year| year as i32);
                // Any date falls on every weekday, and February 29 exists, within this many years.
                nearest(40).map(|offset| near + offset).collect()
            }
        };
        return years
            .into_iter()
            .filter(|year| (1..=9999).contains(year))
            .find_map(|year| (1..=12).flat_map(|month| days(year, month)).find(fits));
    }
    if found.day.is_some() {
        let month = base.year * 12 + base.month as i32 - 1;
        return nearest(480)
            .map(|offset| month + offset)
            .find_map(|month| days(month.div_euclid(12), month.rem_euclid(12) as u32 + 1).find(fits));
    }
    // Only a weekday: the one in this week, which starts on Sunday.
    let sunday = days_from_civil(base.year, base.month, base.day) - i64::from(weekday_index(base.year, base.month, base.day));
    (sunday..sunday + 7).map(super::civil_from_days).find(fits)
}

/// 0, 1, -1, 2, -2 and so on.
fn nearest(limit: i32) -> impl Iterator<Item = i32> {
    std::iter::once(0).chain((1..=limit).flat_map(|offset| [offset, -offset]))
}

fn any_moment() -> DateTimeParts {
    super::example_moment()
}

/// The tokens that the locale's own format for `L`, `LT` or `LTS` consists of, found by looking at what it writes.
fn locale_pieces(token: &str) -> Option<Vec<Piece>> {
    let written = |parts: &DateTimeParts| match token {
        "L" => locale_text(parts, "%x"),
        "LT" => locale_text(parts, "%X").map(|text| without_seconds(&text)),
        _ => locale_text(parts, "%X"),
    };
    // Every number in these is different, and has one digit where it can.
    let sample = DateTimeParts { year: 2033, month: 4, day: 5, hour: 15, minute: 7, second: 9, ..any_moment() };
    let others = [
        DateTimeParts { year: 2044, month: 11, day: 22, hour: 0, minute: 48, second: 36, ..any_moment() },
        DateTimeParts { year: 2009, month: 8, day: 31, hour: 12, minute: 0, second: 58, ..any_moment() },
    ];
    let tokens: &[&str] = if token == "L" {
        &["YYYY", "YY", "MMMM", "MMM", "dddd", "ddd", "MM", "DD", "M", "D"]
    } else {
        &["HH", "hh", "mm", "ss", "A", "a", "h"]
    };
    let text = written(&sample)?;
    let mut rest = text.as_str();
    let mut pattern = String::new();
    while let Some(character) = rest.chars().next() {
        let token = tokens.iter().find_map(|token| {
            let text = super::render_token(token, &sample)?;
            (!text.is_empty()).then(|| rest.strip_prefix(text.as_str()))?.map(|rest| (*token, rest))
        });
        match token {
            Some((token, after)) => {
                pattern.push_str(token);
                rest = after;
            }
            None => {
                pattern.push_str(&if character.is_alphabetic() { format!("[{character}]") } else { character.to_string() });
                rest = &rest[character.len_utf8()..];
            }
        }
    }
    let mut pieces = Vec::new();
    compile(&pattern, &mut pieces).ok()?;
    let found = MomentPattern { pieces };
    others.iter().all(|parts| found.format(parts) == written(parts)).then_some(found.pieces)
}

/// The current moment, to read with. Without a date it is only a time of day.
pub(crate) fn now(has_date: bool, has_time: bool) -> DateTimeParts {
    let now = now_parts().unwrap_or_else(any_moment);
    DateTimeParts { has_date, has_time, ..now }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> DateTimeParts {
        super::super::parse_temporal(text).unwrap().in_local_zone()
    }

    fn read(pattern: &str, text: &str) -> Result<String, ReadError> {
        let (parts, _) = MomentPattern::parse(pattern).unwrap().read(text, &at("2026-12-29 13:45:06"))?;
        Ok(MomentPattern::parse("YYYY-MM-DD HH:mm:ss.SSS").unwrap().format(&parts).unwrap())
    }

    /// Whatever a pattern writes is read back, and writes the same again.
    #[test]
    fn every_token_is_read_back() {
        let moments = ["2024-02-29 00:00:00", "2026-12-29 13:45:06", "2027-01-01 12:00:59.120", "1999-10-31 23:59:59.999"];
        let patterns = [
            "YYYY-MM-DD HH:mm:ss.SSS", "M/D/YY h:mm:ss a", "MMMM Do, YYYY [at] hh:mm A", "ddd, DD MMM YYYY kk:mm", "GGGG-[W]WW-E",
            "YYYY DDDD", "DDDo YYYY", "[Q]Q YYYY", "Qo YYYY", "Mo YYYY", "dddd", "ddd", "dd", "d", "do", "E", "MMM", "MMMM", "D", "Do", "W", "Wo",
            "GG WW", "YYYYMMDDHHmmss", "L LTS", "L LT", "LL", "LLL", "LLLL", "X", "x", "YYYY-MM-DD[T]HH:mm:ssZ", "YYYY-MM-DD HH:mm ZZ z",
            "HH:mm:ss.S", "ss.SSSSSS", "H", "k", "h A", "h:mm", "a", "D MMM", "ddd D MMM", "dddd D",
        ];
        for moment in moments {
            for pattern in patterns {
                let compiled = MomentPattern::parse(pattern).unwrap();
                let text = compiled.format(&at(moment)).unwrap();
                let (parts, spelled) =
                    compiled.read(&text, &at("2026-12-29 13:45:06")).unwrap_or_else(|error| panic!("{pattern}: {text}: {error:?}"));
                assert_eq!(compiled.format(&parts).unwrap(), text, "{pattern}");
                assert_eq!(spelled, text, "{pattern}");
            }
        }
    }

    #[test]
    fn what_a_text_does_not_say_is_filled_in() {
        for (pattern, text, expected) in [
            ("MMMM", "January", "2026-01-01 00:00:00.000"),
            ("YYYY", "2024", "2024-01-01 00:00:00.000"),
            ("MMM YYYY", "Feb 2024", "2024-02-01 00:00:00.000"),
            ("D MMM", "29 Feb", "2028-02-29 00:00:00.000"),
            ("D", "31", "2026-12-31 00:00:00.000"),
            ("dddd", "Sunday", "2026-12-27 00:00:00.000"),
            ("[Q]Q YYYY", "Q3 2025", "2025-07-01 00:00:00.000"),
            ("GGGG-[W]WW", "2027-W01", "2027-01-04 00:00:00.000"),
            ("HH:mm", "09:30", "2026-12-29 09:30:00.000"),
            ("mm", "15", "2026-12-29 13:15:00.000"),
            ("h:mm", "3:20", "2026-12-29 03:20:00.000"),
            ("YY", "69", "1969-01-01 00:00:00.000"),
        ] {
            assert_eq!(read(pattern, text).as_deref(), Ok(expected), "{pattern}: {text}");
        }
    }

    #[test]
    fn a_wrong_text_is_refused() {
        for (pattern, text, error) in [
            ("YYYY-MM-DD", "2026-02-30", ReadError::Value),
            ("YYYY-MM-DD", "2026-13-01", ReadError::Value),
            ("YYYY-MM-DD", "2026-2-3", ReadError::Form),
            ("YYYY-MM-DD", "2026-02-03 ", ReadError::Form),
            ("HH:mm", "24:00", ReadError::Value),
            ("h:mm a", "13:05 pm", ReadError::Value),
            ("MMMM D", "Janury 5", ReadError::Form),
            // December 29 of 2026 is a Tuesday.
            ("dddd, MMMM D, YYYY", "Monday, December 29, 2026", ReadError::Value),
        ] {
            assert_eq!(read(pattern, text), Err(error), "{pattern}: {text}");
        }
    }

    #[test]
    fn names_are_spelled_as_the_pattern_writes_them() {
        let pattern = MomentPattern::parse("MMMM Do, h:mm A").unwrap();
        let (_, spelled) = pattern.read("january 5TH, 3:20 pm", &now(true, true)).unwrap();
        assert_eq!(spelled, "January 5th, 3:20 PM");
    }
}
