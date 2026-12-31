//! Reads text that was written with a Moment pattern back into a date and time.

use std::ops::Range;

use relm4::gtk::glib;
use unicode_normalization::UnicodeNormalization;

use super::super::languages::{Language, english, system};
use super::{
    DateTimeParts, MomentPattern, Piece, day_of_year, days_from_civil, days_in_month, iso_week, local_week, now_parts, weekday_index, without_marks,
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
    local_week: Option<i64>,
    local_week_year: Option<i64>,
    short_local_week_year: Option<i64>,
    /// How the region counts weeks.
    week_rule: (i32, i32),
    hour: Option<i64>,
    hour12: Option<i64>,
    /// The minutes of the day that the word for AM or PM is used for.
    half: Option<Vec<Range<u32>>>,
    minute: Option<i64>,
    second: Option<i64>,
    millis: Option<i64>,
    offset: Option<i32>,
    zone: Option<String>,
    unix_millis: Option<i64>,
}

/// One way to read a token at the start of a text.
struct Reading {
    length: usize,
    say: Box<dyn Fn(&mut Found) -> bool>,
}

impl Reading {
    fn new(length: usize, say: impl Fn(&mut Found) -> bool + 'static) -> Self {
        Self { length, say: Box::new(say) }
    }
}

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
    /// Reads `text`, which must be the whole of a value written with this pattern in `language`, and returns it with its
    /// proper spelling, as the pattern writes it: numbers may have a leading zero, and names and AM/PM may be typed in any case, without accents, and in the language of this computer or
    /// English. What the pattern does not say comes from `base` when it is a larger unit than one that it does say, and is
    /// the start of that otherwise. Marks for the direction of text do not matter, and are not in the spelling.
    pub(crate) fn read(&self, text: &str, base: &DateTimeParts, language: &'static Language) -> Result<(DateTimeParts, String), ReadError> {
        let whole = self.expanded(Some(language));
        let mut languages = vec![language];
        for other in [system(), english()] {
            if !languages.iter().any(|known| known.code == other.code) {
                languages.push(other);
            }
        }
        let mut reader = Reader { languages, base, has_form: false };
        let found = Found { week_rule: language.week(), ..Found::default() };
        let mut typed = Vec::new();
        let Some(parts) = reader.read(&whole.pieces, &without_marks(text), &found, &mut typed) else {
            return Err(if reader.has_form { ReadError::Value } else { ReadError::Form });
        };
        let pattern = whole.source();
        let spelled = whole.pieces.iter().zip(typed).map(|(piece, typed)| typed.or_else(|| piece.write(&parts, Some(language), &pattern)));
        let spelled = spelled.collect::<Option<String>>().ok_or(ReadError::Value)?;
        Ok((parts, without_marks(&spelled)))
    }
}

struct Reader<'a> {
    /// The languages that names can be in, the one of the pattern first.
    languages: Vec<&'static Language>,
    base: &'a DateTimeParts,
    /// Whether the text has the form of the pattern, also when there is no such date.
    has_form: bool,
}

impl Reader<'_> {
    /// Reads the rest of a text. `typed` gets the text of a piece that cannot be written again from what was read, and
    /// nothing for the others.
    fn read(&mut self, pieces: &[Piece], rest: &str, found: &Found, typed: &mut Vec<Option<String>>) -> Option<DateTimeParts> {
        let Some((piece, pieces)) = pieces.split_first() else {
            if !rest.is_empty() {
                return None;
            }
            self.has_form = true;
            return resolve(found, self.base);
        };
        let before = typed.len();
        match piece {
            Piece::Literal { text, .. } => {
                let rest = rest.strip_prefix(without_marks(text).as_str())?;
                typed.push(None);
                if let Some(parts) = self.read(pieces, rest, found, typed) {
                    return Some(parts);
                }
            }
            Piece::Token(token) => {
                for reading in self.readings(token, rest) {
                    let mut found = found.clone();
                    if !(reading.say)(&mut found) {
                        // Two tokens for the same thing that say something different.
                        self.has_form = true;
                        continue;
                    }
                    let (text, rest) = rest.split_at(reading.length);
                    typed.truncate(before);
                    // A moment has no more than milliseconds.
                    typed.push(token.starts_with("SSSS").then(|| text.to_string()));
                    if let Some(parts) = self.read(pieces, rest, &found, typed) {
                        return Some(parts);
                    }
                }
            }
        }
        typed.truncate(before);
        None
    }

    /// The names at the start of `rest`: those of the first language first, and the longest of each first. What they say is
    /// their index.
    fn names(
        &self,
        rest: &str,
        names: fn(&Language) -> Vec<(usize, &str)>,
        say: fn(&mut Found, i64) -> bool,
    ) -> Vec<Reading> {
        let mut readings = Vec::new();
        for language in &self.languages {
            let mut known: Vec<_> =
                names(language).into_iter().filter_map(|(index, name)| Some((same_text(rest, name)?, index as i64))).collect();
            known.sort_by_key(|(length, _)| std::cmp::Reverse(*length));
            known.dedup();
            readings.extend(known.into_iter().map(|(length, index)| Reading::new(length, move |found| say(found, index))));
        }
        readings
    }

    /// The ordinals at the start of `rest`, such as 1st. `token` is the one that writes the number itself.
    fn ordinals(&self, rest: &str, token: &str, numbers: Range<u32>, say: fn(&mut Found, i64) -> bool) -> Vec<Reading> {
        let mut readings = Vec::new();
        for language in &self.languages {
            let mut known: Vec<_> = numbers
                .clone()
                .filter_map(|number| Some((same_text(rest, &language.ordinal(token, number))?, i64::from(number))))
                .collect();
            known.sort_by_key(|(length, _)| std::cmp::Reverse(*length));
            readings.extend(known.into_iter().map(|(length, number)| Reading::new(length, move |found| say(found, number))));
        }
        readings
    }

    /// The words for AM and PM at the start of `rest`.
    fn halves(&self, rest: &str) -> Vec<Reading> {
        let mut readings = Vec::new();
        for language in &self.languages {
            let mut known: Vec<_> =
                language.halves().into_iter().filter_map(|(word, ranges)| Some((same_text(rest, word)?, ranges))).collect();
            known.sort_by_key(|(length, _)| std::cmp::Reverse(*length));
            readings.extend(
                known.into_iter().map(|(length, ranges)| Reading::new(length, move |found| agree(&mut found.half, ranges.clone()))),
            );
        }
        readings
    }

    /// Every way to read a token at the start of `rest`.
    fn readings(&self, token: &str, rest: &str) -> Vec<Reading> {
        match token {
            "YYYY" => numbers(rest, 4..=4, |found, year| agree(&mut found.year, year)),
            "YY" => numbers(rest, 2..=2, |found, year| agree(&mut found.short_year, year)),
            "Q" => numbers(rest, 1..=1, |found, quarter| agree(&mut found.quarter, quarter)),
            "Qo" => self.ordinals(rest, "Q", 1..5, |found, quarter| agree(&mut found.quarter, quarter)),
            "M" => numbers(rest, 1..=2, |found, month| agree(&mut found.month, month)),
            "MM" => numbers(rest, 2..=2, |found, month| agree(&mut found.month, month)),
            "Mo" => self.ordinals(rest, "M", 1..13, |found, month| agree(&mut found.month, month)),
            "MMM" => self.names(rest, |language| language.months_short.all().collect(), |found, index| agree(&mut found.month, index + 1)),
            "MMMM" => self.names(rest, |language| language.months.all().collect(), |found, index| agree(&mut found.month, index + 1)),
            "D" => numbers(rest, 1..=2, |found, day| agree(&mut found.day, day)),
            "DD" => numbers(rest, 2..=2, |found, day| agree(&mut found.day, day)),
            "Do" => self.ordinals(rest, "D", 1..32, |found, day| agree(&mut found.day, day)),
            "DDD" => numbers(rest, 1..=3, |found, day| agree(&mut found.day_of_year, day)),
            "DDDD" => numbers(rest, 3..=3, |found, day| agree(&mut found.day_of_year, day)),
            "DDDo" => self.ordinals(rest, "DDD", 1..367, |found, day| agree(&mut found.day_of_year, day)),
            "d" => numbers(rest, 1..=1, |found, day| day < 7 && agree(&mut found.weekday, day)),
            "do" => self.ordinals(rest, "d", 0..7, |found, day| day < 7 && agree(&mut found.weekday, day)),
            "E" => numbers(rest, 1..=1, |found, day| (1..=7).contains(&day) && agree(&mut found.weekday, day % 7)),
            "dd" => self.names(rest, |language| indexed(&language.weekdays_min), |found, index| agree(&mut found.weekday, index)),
            "ddd" => self.names(rest, |language| indexed(&language.weekdays_short), |found, index| agree(&mut found.weekday, index)),
            "dddd" => self.names(rest, |language| language.weekdays.all().collect(), |found, index| agree(&mut found.weekday, index)),
            "W" => numbers(rest, 1..=2, |found, week| agree(&mut found.week, week)),
            "WW" => numbers(rest, 2..=2, |found, week| agree(&mut found.week, week)),
            "Wo" => self.ordinals(rest, "W", 1..54, |found, week| agree(&mut found.week, week)),
            "GGGG" => numbers(rest, 4..=4, |found, year| agree(&mut found.week_year, year)),
            "GG" => numbers(rest, 2..=2, |found, year| agree(&mut found.short_week_year, year)),
            "w" => numbers(rest, 1..=2, |found, week| agree(&mut found.local_week, week)),
            "ww" => numbers(rest, 2..=2, |found, week| agree(&mut found.local_week, week)),
            "wo" => self.ordinals(rest, "w", 1..54, |found, week| agree(&mut found.local_week, week)),
            "gggg" => numbers(rest, 4..=4, |found, year| agree(&mut found.local_week_year, year)),
            "gg" => numbers(rest, 2..=2, |found, year| agree(&mut found.short_local_week_year, year)),
            "e" => numbers(rest, 1..=1, |found, day| {
                let first = i64::from(found.week_rule.0);
                day < 7 && agree(&mut found.weekday, (day + first) % 7)
            }),
            "H" => numbers(rest, 1..=2, |found, hour| hour < 24 && agree(&mut found.hour, hour)),
            "HH" => numbers(rest, 2..=2, |found, hour| hour < 24 && agree(&mut found.hour, hour)),
            "k" => numbers(rest, 1..=2, |found, hour| (1..=24).contains(&hour) && agree(&mut found.hour, hour % 24)),
            "kk" => numbers(rest, 2..=2, |found, hour| (1..=24).contains(&hour) && agree(&mut found.hour, hour % 24)),
            "h" => numbers(rest, 1..=2, |found, hour| (1..=12).contains(&hour) && agree(&mut found.hour12, hour)),
            "hh" => numbers(rest, 2..=2, |found, hour| (1..=12).contains(&hour) && agree(&mut found.hour12, hour)),
            "A" | "a" => self.halves(rest),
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
                        Reading::new(length, move |found| agree(&mut found.millis, millis))
                    })
                    .into_iter()
                    .collect()
            }
            "Z" | "ZZ" => offset(rest, token == "Z").into_iter().collect(),
            "z" => (0..=rest.chars().take_while(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-')).count().min(6))
                .rev()
                .map(|length| {
                    let name = rest[..length].to_string();
                    Reading::new(length, move |found| agree(&mut found.zone, name.clone()))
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
                        Some(Reading::new(length, move |found| agree(&mut found.unix_millis, millis)))
                    })
                    .collect()
            }
            _ => Vec::new(),
        }
    }
}

fn indexed(names: &[String]) -> Vec<(usize, &str)> {
    names.iter().map(String::as_str).enumerate().collect()
}

/// A number at the start of `rest`, in every number of digits that is allowed.
fn numbers(rest: &str, digits: std::ops::RangeInclusive<usize>, say: fn(&mut Found, i64) -> bool) -> Vec<Reading> {
    digits
        .rev()
        .filter_map(|length| {
            let text = rest.get(..length)?;
            let number: i64 = text.bytes().all(|byte| byte.is_ascii_digit()).then(|| text.parse().ok())??;
            Some(Reading::new(length, move |found| say(found, number)))
        })
        .collect()
}

/// The length of `expected` at the start of `text`, in any mix of upper and lower case. Accents, and the period of a short
/// name, can be left out.
fn same_text(text: &str, expected: &str) -> Option<usize> {
    if expected.is_empty() {
        return None;
    }
    let simple = |text: &str| -> Vec<char> {
        text.chars().flat_map(char::to_lowercase).nfd().filter(|ch| !matches!(ch, '\u{300}'..='\u{36f}')).collect()
    };
    let starts_with = |expected: &str| {
        let expected = simple(expected);
        let mut known = 0;
        let mut ends = text.char_indices().map(|(start, character)| (start + character.len_utf8(), character)).peekable();
        while known < expected.len() {
            let (end, character) = ends.next()?;
            let characters = simple(character.encode_utf8(&mut [0; 4]));
            if !expected[known..].starts_with(&characters) {
                return None;
            }
            known += characters.len();
            // An accent that is a character of its own belongs to the letter before it.
            let is_whole = known == expected.len() && !ends.peek().is_some_and(|(_, next)| matches!(next, '\u{300}'..='\u{36f}'));
            if is_whole {
                return Some(end);
            }
            if known == expected.len() {
                return ends.take_while(|(_, next)| matches!(next, '\u{300}'..='\u{36f}')).last().map(|(end, _)| end);
            }
        }
        None
    };
    starts_with(expected).or_else(|| starts_with(expected.strip_suffix('.')?))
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
    Some(Reading::new(length, move |found| hours < 24 && minutes < 60 && agree(&mut found.offset, offset)))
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
        let same = |said: Option<i64>, is: u32| said.is_none_or(|said| said == i64::from(is));
        let agrees = found.says((parts.year, parts.month, parts.day))
            && same(found.hour, parts.hour)
            && found.hour12.is_none_or(|said| said % 12 == i64::from(parts.hour % 12))
            && found.in_half(i64::from(parts.hour), i64::from(parts.minute))
            && same(found.minute, parts.minute)
            && same(found.second, parts.second);
        return agrees.then_some(parts);
    }
    let (year, month, day) = if base.has_date { find_date(found, base)? } else { (base.year, base.month, base.day) };
    let hour = match found.hour_of_day()? {
        Some(hour) => hour as u32,
        None if !found.has_date() && (found.minute.is_some() || found.second.is_some() || found.millis.is_some()) => base.hour,
        None => 0,
    };
    let from_base = !found.has_date() && found.hour.is_none() && found.hour12.is_none() && found.half.is_none();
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
        let parts = [self.month, self.quarter, self.day, self.day_of_year, self.weekday, self.week, self.local_week];
        parts.iter().any(Option::is_some) || self.has_year()
    }

    fn has_year(&self) -> bool {
        self.year.or(self.short_year).is_some() || self.any_week_year().is_some()
    }

    /// The year that the week belongs to, however it was said.
    fn any_week_year(&self) -> Option<i64> {
        let short = self.short_week_year.or(self.short_local_week_year).map(full_year);
        self.week_year.or(self.local_week_year).or(short)
    }

    /// Whether a time is in the part of the day that was said.
    fn in_half(&self, hour: i64, minute: i64) -> bool {
        self.half.as_ref().is_none_or(|ranges| ranges.iter().any(|range| range.contains(&((hour * 60 + minute) as u32))))
    }

    /// The hour from 0 to 23, if one was said, and `None` when there is no such hour. An hour on a 12-hour clock without AM or
    /// PM is before noon.
    fn hour_of_day(&self) -> Option<Option<i64>> {
        let minute = self.minute.unwrap_or(0);
        match (self.hour, self.hour12, &self.half) {
            (Some(hour), hour12, _) => {
                (self.in_half(hour, minute) && hour12.is_none_or(|hour12| hour12 % 12 == hour % 12)).then_some(Some(hour))
            }
            (None, Some(hour), _) => [hour % 12, hour % 12 + 12].into_iter().find(|hour| self.in_half(*hour, minute)).map(Some),
            // The first whole hour of that part of the day.
            (None, None, Some(ranges)) => Some(ranges.first().map(|range| i64::from(range.start.div_ceil(60)))),
            (None, None, None) => Some(None),
        }
    }

    /// Whether everything that was said about the date is true of this one.
    fn says(&self, (year, month, day): (i32, u32, u32)) -> bool {
        let same = |said: Option<i64>, is: &dyn Fn() -> i64| said.is_none_or(|said| said == is());
        let week = || iso_week(year, month, day);
        let local_week = || local_week(year, month, day, self.week_rule);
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
            && same(self.local_week, &|| local_week().0.into())
            && same(self.local_week_year, &|| local_week().1.into())
            && same(self.short_local_week_year.map(full_year), &|| local_week().1.into())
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
    if found.has_year() || found.week.or(found.local_week).or(found.month).or(found.quarter).or(found.day_of_year).is_some() {
        // A week can belong to the year before or after the one that its days are in.
        let years: Vec<i32> = match found.year.or(found.short_year.map(full_year)) {
            Some(year) => vec![year as i32],
            None => {
                let near = found.any_week_year().map_or(base.year, |year| year as i32);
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

/// The current moment, to read with. Without a date it is only a time of day.
pub(crate) fn now(has_date: bool, has_time: bool) -> DateTimeParts {
    let now = now_parts().unwrap_or_else(super::example_moment);
    DateTimeParts { has_date, has_time, ..now }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> DateTimeParts {
        super::super::parse_temporal(text).unwrap().in_local_zone()
    }

    fn read(pattern: &str, text: &str) -> Result<String, ReadError> {
        let (parts, _) = MomentPattern::parse(pattern).unwrap().read(text, &at("2026-12-29 13:45:06"), english())?;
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
            "gggg-ww-e", "gg w", "wo gggg", "l LT", "ll", "lll", "llll",
        ];
        for moment in moments {
            for pattern in patterns {
                let compiled = MomentPattern::parse(pattern).unwrap();
                let text = compiled.format_in(&at(moment), Some(english())).unwrap();
                let (parts, spelled) =
                    compiled.read(&text, &at("2026-12-29 13:45:06"), english()).unwrap_or_else(|error| panic!("{pattern}: {text}: {error:?}"));
                assert_eq!(compiled.format_in(&parts, Some(english())).unwrap(), text, "{pattern}");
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

    /// What each language writes for a date and time is read back as the same.
    #[test]
    fn every_language_is_read_back() {
        let base = at("2026-12-29 13:45:06");
        for language in super::super::super::languages::all() {
            for pattern in ["dddd, D MMMM YYYY h:mm A", "ddd MMM Do YYYY h:mm:ss a", "LLLL", "llll", "L LTS", "MMMM", "w gggg e", "DDDo Wo Qo YYYY", "dd DD-MMM-YYYY"] {
                let pattern = MomentPattern::parse(pattern).unwrap();
                for moment in ["2024-02-29 00:05:00", "2026-05-03 11:31:00", "2026-08-18 12:00:00", "2025-09-10 15:59:00", "2026-03-27 20:20:00"] {
                    let text = pattern.format_in(&at(moment), Some(language)).unwrap();
                    let (parts, spelled) = pattern
                        .read(&text, &base, language)
                        .unwrap_or_else(|error| panic!("{} {}: {text}: {error:?}", language.code, pattern.text()));
                    assert_eq!(spelled, without_marks(&text), "{}", language.code);
                    assert_eq!(pattern.format_in(&parts, Some(language)).unwrap(), text, "{}", language.code);
                }
            }
        }
    }

    /// The query gets the language of the pattern, whatever language is typed.
    #[test]
    fn names_can_be_typed_in_english_and_without_accents() {
        let language = |code| super::super::super::languages::find(code).unwrap();
        for (code, pattern, typed, spelled) in [
            ("de", "D MMMM YYYY", "5 March 2026", "5 März 2026"),
            ("de", "D MMMM YYYY", "5 marz 2026", "5 März 2026"),
            ("de", "D MMMM YYYY", "5 MA\u{308}RZ 2026", "5 März 2026"),
            ("de", "MMM", "jan", "Jan."),
            ("fr", "dddd D MMMM", "Tuesday 1 december", "mardi 1 décembre"),
            ("ru", "D MMMM", "5 март", "5 марта"),
            ("de", "Do MMM", "5th mar", "5. März"),
            ("zh-CN", "A h:mm", "PM 3:20", "下午 3:20"),
        ] {
            let pattern = MomentPattern::parse(pattern).unwrap();
            assert_eq!(pattern.read(typed, &at("2026-12-29 13:45:06"), language(code)).map(|read| read.1).as_deref(), Ok(spelled), "{code} {typed}");
        }
        assert!(MomentPattern::parse("MMMM").unwrap().read("Mrz", &now(true, true), language("de")).is_err());
    }

    #[test]
    fn names_are_spelled_as_the_pattern_writes_them() {
        let pattern = MomentPattern::parse("MMMM Do, h:mm A").unwrap();
        let (_, spelled) = pattern.read("january 5TH, 3:20 pm", &now(true, true), english()).unwrap();
        assert_eq!(spelled, "January 5th, 3:20 PM");
    }

    /// The query gets a value as the pattern writes it, however it was typed.
    #[test]
    fn numbers_are_written_as_the_pattern_has_them() {
        for (pattern, typed, spelled) in [
            ("M/D/YYYY", "01/05/2026", "1/5/2026"),
            ("H:mm", "09:05", "9:05"),
            ("h:mm A", "03:20 pm", "3:20 PM"),
            ("w gggg", "01 2026", "1 2026"),
            ("HH:mm:ss.SSSSSS", "09:05:01.123456", "09:05:01.123456"),
        ] {
            let read = MomentPattern::parse(pattern).unwrap().read(typed, &at("2026-12-29 13:45:06"), english()).unwrap();
            assert_eq!(read.1, spelled, "{pattern}");
        }
    }

    /// Nobody can type the marks in this format, and in a query they would make equal dates different.
    #[test]
    fn marks_for_the_direction_are_not_needed_and_not_kept() {
        let arabic = super::super::super::languages::find("ar").unwrap();
        let pattern = MomentPattern::parse("L").unwrap();
        let written = pattern.format_in(&at("2026-12-29 00:00:00"), Some(arabic)).unwrap();
        assert_eq!(written, "29/\u{200f}12/\u{200f}2026");
        for typed in ["29/12/2026", written.as_str()] {
            let (parts, spelled) = pattern.read(typed, &at("2026-01-01 00:00:00"), arabic).unwrap();
            assert_eq!((parts.month, parts.day, spelled.as_str()), (12, 29, "29/12/2026"));
        }
    }
}
