//! Calendar and elapsed-time occurrence calculation with an explicit UTC contract.

use chrono::{Offset, TimeZone};
use croner::{CivilDateTime, CronDateTime, Resolution, Weekday, errors::CronError};
use relm4::gtk::glib;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

/// Persisted schedule semantics; UTC cron does not change when the computer moves zones.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum ScheduleRule {
    CronUtc {
        expression: String,
    },
    /// Calendar fields entered locally, evaluated at the captured fixed UTC offset (no DST drift).
    CronFixedOffset {
        expression: String,
        offset_seconds: i32,
    },
    /// Calendar fields follow a named zone, including its daylight-saving transitions.
    CronTimezone { expression: String, timezone: String },
    /// Calendar fields always follow the computer's current local timezone.
    CronLocal { expression: String },
    /// Wall-clock minute multiples from midnight; None follows the computer timezone.
    DailyInterval { minutes: u32, timezone: Option<String> },
    Interval {
        seconds: i64,
        anchor: i64,
    },
    Once {
        at: i64,
    },
}

impl ScheduleRule {
    /// Rejects unsupported expressions and unsafe interval arithmetic before persistence.
    pub(crate) fn validate(&self) -> Result<(), String> {
        match self {
            Self::DailyInterval { minutes, timezone } => {
                if !(1..1440).contains(minutes) { return Err("Choose an interval from 1 to 1439 minutes.".into()); }
                if let Some(timezone) = timezone { ScheduleTimezone::parse(timezone)?; }
            }
            Self::CronFixedOffset {
                expression,
                offset_seconds,
            } => {
                if !(-86399..=86399).contains(offset_seconds) {
                    return Err("Schedule timezone offset must be less than 24 hours.".into());
                }
                super::parse_cron(expression)?;
            }
            Self::CronUtc { expression } => {
                super::parse_cron(expression)?;
            }
            Self::CronLocal { expression } => {
                super::parse_cron(expression)?;
            }
            Self::CronTimezone { expression, timezone } => {
                ScheduleTimezone::parse(timezone)?;
                super::parse_cron(expression)?;
            }
            Self::Interval { seconds, anchor } => {
                if *seconds < 60 {
                    return Err("Intervals must be at least one minute.".into());
                }
                UtcInstant::new(*anchor)?;
            }
            Self::Once { at } => {
                UtcInstant::new(*at)?;
            }
        }
        Ok(())
    }

    /// Finds the first occurrence strictly after a persisted checkpoint.
    pub(crate) fn next_after(&self, after: i64) -> Result<Option<i64>, String> {
        self.validate()?;
        match self {
            Self::DailyInterval { minutes, timezone } => daily_interval_occurrence(after, *minutes, timezone.as_deref(), true),
            Self::CronLocal { expression } => {
                if let ScheduleTimezone::Named(zone) = ScheduleTimezone::local() {
                    return named_cron_occurrence(expression, zone.name(), after, true);
                }
                let zone = glib::TimeZone::local();
                let local_after = glib::DateTime::from_unix_utc(after)
                    .map_err(|e| e.to_string())?
                    .to_timezone(&zone)
                    .map_err(|e| e.to_string())?;
                super::parse_cron(expression)?
                    .find_next_occurrence(&ZonedInstant { date: local_after, zone }, false)
                    .map(|instant| Some(instant.date.to_unix()))
                    .map_err(|error| error.to_string())
            }
            Self::CronTimezone { expression, timezone } => named_cron_occurrence(expression, timezone, after, true),
            Self::CronFixedOffset {
                expression,
                offset_seconds,
            } => {
                // Evaluate calendar fields on the captured wall-clock axis,
                // then recover the real UTC instant. Shifting the timestamp
                // preserves month/day/weekday boundaries that a simple rewrite
                // of the cron hour field would get wrong near midnight.
                let shifted = after
                    .checked_add(i64::from(*offset_seconds))
                    .ok_or("Schedule timestamp overflow")?;
                Self::CronUtc {
                    expression: expression.clone(),
                }
                .next_after(shifted)?
                .map(|at| {
                    at.checked_sub(i64::from(*offset_seconds))
                        .ok_or_else(|| "Schedule timestamp overflow".into())
                })
                .transpose()
            }
            Self::Once { at } => Ok((*at > after).then_some(*at)),
            Self::Interval { seconds, anchor } => {
                if after < *anchor {
                    return Ok(Some(*anchor));
                }
                let steps = after
                    .checked_sub(*anchor)
                    .and_then(|delta| delta.checked_div(*seconds))
                    .and_then(|steps| steps.checked_add(1))
                    .ok_or("Schedule interval overflow")?;
                let at = steps
                    .checked_mul(*seconds)
                    .and_then(|delta| anchor.checked_add(delta))
                    .ok_or("Schedule interval overflow")?;
                UtcInstant::new(at)?;
                Ok(Some(at))
            }
            Self::CronUtc { expression } => super::parse_cron(expression)?
                .find_next_occurrence(&UtcInstant::new(after)?, false)
                .map(|instant| Some(instant.0.to_unix()))
                .map_err(|e| e.to_string()),
        }
    }

    /// Finds the latest occurrence at or before a boundary without scanning a long backlog.
    pub(crate) fn previous_at(&self, before: i64) -> Result<Option<i64>, String> {
        self.validate()?;
        match self {
            Self::DailyInterval { minutes, timezone } => daily_interval_occurrence(before, *minutes, timezone.as_deref(), false),
            Self::CronLocal { expression } => {
                if let ScheduleTimezone::Named(zone) = ScheduleTimezone::local() {
                    return named_cron_occurrence(expression, zone.name(), before, false);
                }
                let zone = glib::TimeZone::local();
                let local_before = glib::DateTime::from_unix_utc(before)
                    .map_err(|e| e.to_string())?
                    .to_timezone(&zone)
                    .map_err(|e| e.to_string())?;
                super::parse_cron(expression)?
                    .find_previous_occurrence(&ZonedInstant { date: local_before, zone }, true)
                    .map(|instant| Some(instant.date.to_unix()))
                    .map_err(|error| error.to_string())
            }
            Self::CronTimezone { expression, timezone } => named_cron_occurrence(expression, timezone, before, false),
            Self::CronFixedOffset {
                expression,
                offset_seconds,
            } => {
                let shifted = before
                    .checked_add(i64::from(*offset_seconds))
                    .ok_or("Schedule timestamp overflow")?;
                Self::CronUtc {
                    expression: expression.clone(),
                }
                .previous_at(shifted)?
                .map(|at| {
                    at.checked_sub(i64::from(*offset_seconds))
                        .ok_or_else(|| "Schedule timestamp overflow".into())
                })
                .transpose()
            }
            Self::Once { at } => Ok((*at <= before).then_some(*at)),
            Self::Interval { seconds, anchor } => {
                if before < *anchor {
                    return Ok(None);
                }
                let steps = before
                    .checked_sub(*anchor)
                    .ok_or("Schedule interval overflow")?
                    / seconds;
                Ok(Some(
                    anchor
                        .checked_add(
                            steps
                                .checked_mul(*seconds)
                                .ok_or("Schedule interval overflow")?,
                        )
                        .ok_or("Schedule interval overflow")?,
                ))
            }
            Self::CronUtc { expression } => super::parse_cron(expression)?
                .find_previous_occurrence(&UtcInstant::new(before)?, true)
                .map(|instant| Some(instant.0.to_unix()))
                .map_err(|e| e.to_string()),
        }
    }

    /// Supplies the editor/list with a readable description and explicit time basis.
    pub(crate) fn description(&self) -> Result<String, String> {
        self.validate()?;
        Ok(match self {
            Self::CronFixedOffset {
                expression,
                offset_seconds,
            } => format!(
                "{} (fixed {})",
                super::parse_cron(expression)?.describe(),
                offset_label(*offset_seconds)
            ),
            Self::CronUtc { expression } => {
                format!("{} (UTC)", super::parse_cron(expression)?.describe())
            }
            Self::CronLocal { expression } => {
                format!("{} (my timezone)", super::parse_cron(expression)?.describe())
            }
            Self::CronTimezone { expression, timezone } => format!(
                "{} ({timezone})",
                super::parse_cron(expression)?.describe()
            ),
            Self::DailyInterval { minutes, .. } => format!("Every {minutes} minutes, resetting at midnight"),
            Self::Interval { seconds, .. } => format!("Every {} minutes", seconds / 60),
            Self::Once { at } => format!(
                "Once at {}",
                glib::DateTime::from_unix_utc(*at)
                    .map_err(|e| e.to_string())?
                    .format("%Y-%m-%d %H:%M UTC")
                    .map_err(|e| e.to_string())?
            ),
        })
    }
}

/// Labels the stored time basis without implying that later timezone/DST changes move the job.
pub(crate) fn offset_label(seconds: i32) -> String {
    let magnitude = i64::from(seconds).abs();
    let mut label = format!(
        "UTC{}{:02}:{:02}",
        if seconds < 0 { "-" } else { "+" },
        magnitude / 3600,
        (magnitude % 3600) / 60
    );
    if magnitude % 60 != 0 {
        label.push_str(&format!(":{:02}", magnitude % 60));
    }
    label
}

/// Plans one bounded reconciliation without walking every occurrence in a long outage.
pub(crate) fn missed_occurrences(
    rule: &ScheduleRule,
    since: i64,
    now: i64,
    policy: super::configuration::MissedRunPolicy,
    selection: Option<super::configuration::CatchUpSelection>,
    catch_up: bool,
    available: usize,
) -> Result<Vec<i64>, String> {
    use super::configuration::{CatchUpSelection, MissedRunPolicy};
    if since >= now || available == 0 {
        return Ok(Vec::new());
    }
    if catch_up && matches!(policy, MissedRunPolicy::Skip) {
        return Ok(Vec::new());
    }
    let newest = catch_up
        && (matches!(policy, MissedRunPolicy::Latest | MissedRunPolicy::All)
            || matches!(selection, Some(CatchUpSelection::Newest)));
    let limit = if catch_up && matches!(policy, MissedRunPolicy::Latest) {
        1
    } else {
        available.min(super::MAX_MISSED_OCCURRENCES)
    };
    let mut result = Vec::new();
    let mut cursor = if newest { now } else { since };
    for _ in 0..limit {
        let next = if newest {
            rule.previous_at(cursor)?
        } else {
            rule.next_after(cursor)?
        };
        let Some(at) = next else {
            break;
        };
        if at <= since || at > now {
            break;
        }
        result.push(at);
        cursor = if newest {
            at.checked_sub(1).ok_or("Occurrence timestamp underflow")?
        } else {
            at
        };
    }
    if newest {
        result.reverse();
    }
    Ok(result)
}

/// Connects Croner to the existing GLib clock API without another date dependency.
#[derive(Clone)]
struct UtcInstant(glib::DateTime);

impl UtcInstant {
    /// Checks GLib's representable range before handing a timestamp to Croner.
    fn new(at: i64) -> Result<Self, String> {
        glib::DateTime::from_unix_utc(at)
            .map(Self)
            .map_err(|e| e.to_string())
    }
}

impl CronDateTime for UtcInstant {
    /// UTC has no ambiguous or nonexistent local civil times.
    fn to_civil(&self) -> CivilDateTime {
        CivilDateTime::from_ymd_hms(
            self.0.year(),
            self.0.month() as u32,
            self.0.day_of_month() as u32,
            self.0.hour() as u32,
            self.0.minute() as u32,
            self.0.second() as u32,
        )
        .expect("GLib provided a valid date")
    }
    /// Converts GLib's Monday-based numbering to Croner's Sunday-based numbering.
    fn civil_weekday(&self) -> Weekday {
        Weekday::from_days_from_sunday(self.0.day_of_week() as u32 % 7)
    }
    /// Resolves a Croner calendar candidate using the same fixed UTC timezone.
    fn resolve_civil(&self, civil: CivilDateTime) -> Result<Resolution<Self>, CronError> {
        glib::DateTime::new(
            &glib::TimeZone::utc(),
            civil.year(),
            civil.month() as i32,
            civil.day() as i32,
            civil.hour() as i32,
            civil.minute() as i32,
            civil.second() as f64,
        )
        .map(|date| Resolution::Single(Self(date)))
        .map_err(|_| CronError::InvalidDate)
    }
    /// Advances absolute time with checked integer arithmetic.
    fn checked_add_seconds(&self, seconds: i64) -> Option<Self> {
        Self::new(self.0.to_unix().checked_add(seconds)?).ok()
    }
    /// Compares absolute instants rather than formatted dates.
    fn cmp_instant(&self, other: &Self) -> Ordering {
        self.0.to_unix().cmp(&other.0.to_unix())
    }
}

/// Represents absolute instants while exposing their civil clock in a named timezone.
#[derive(Clone)]
struct ZonedInstant {
    date: glib::DateTime,
    zone: glib::TimeZone,
}

impl CronDateTime for ZonedInstant {
    fn to_civil(&self) -> CivilDateTime {
        CivilDateTime::from_ymd_hms(
            self.date.year(),
            self.date.month() as u32,
            self.date.day_of_month() as u32,
            self.date.hour() as u32,
            self.date.minute() as u32,
            self.date.second() as u32,
        )
        .expect("GLib date is valid")
    }
    fn civil_weekday(&self) -> Weekday {
        Weekday::from_days_from_sunday(self.date.day_of_week() as u32 % 7)
    }
    fn resolve_civil(&self, civil: CivilDateTime) -> Result<Resolution<Self>, CronError> {
        let naive = glib::DateTime::new(
            &glib::TimeZone::utc(),
            civil.year(),
            civil.month() as i32,
            civil.day() as i32,
            civil.hour() as i32,
            civil.minute() as i32,
            civil.second() as f64,
        )
        .map_err(|_| CronError::InvalidDate)?
        .to_unix();

        // A civil timestamp can map to zero, one, or two UTC instants near a
        // timezone transition. Nearby interval offsets find those mappings
        // without scanning every minute in a two-day window.
        let mut offsets = Vec::new();
        for probe in [naive - 86_400, naive - 43_200, naive, naive + 43_200, naive + 86_400] {
            let interval = self.zone.find_interval(glib::TimeType::Universal, probe);
            if interval >= 0 {
                let offset = self.zone.offset(interval);
                if !offsets.contains(&offset) {
                    offsets.push(offset);
                }
            }
        }

        let mut candidates = Vec::new();
        for offset in offsets {
            let at = naive - i64::from(offset);
            let date = glib::DateTime::from_unix_utc(at)
                .map_err(|_| CronError::InvalidDate)?
                .to_timezone(&self.zone)
                .map_err(|_| CronError::InvalidDate)?;
            if date.year() == civil.year()
                && date.month() as u32 == civil.month()
                && date.day_of_month() as u32 == civil.day()
                && date.hour() as u32 == civil.hour()
                && date.minute() as u32 == civil.minute()
            {
                candidates.push(Self {
                    date,
                    zone: self.zone.clone(),
                });
            }
        }
        candidates.sort_by_key(|candidate| candidate.date.to_unix());
        candidates.dedup_by_key(|candidate| candidate.date.to_unix());
        Ok(match candidates.len() {
            0 => Resolution::Gap,
            1 => Resolution::Single(candidates.remove(0)),
            _ => Resolution::Ambiguous(candidates.remove(0), candidates.remove(0)),
        })
    }
    fn checked_add_seconds(&self, seconds: i64) -> Option<Self> {
        let date = self.date.add_seconds(seconds as f64).ok()?;
        Some(Self {
            date,
            zone: self.zone.clone(),
        })
    }
    fn cmp_instant(&self, other: &Self) -> Ordering {
        self.date.to_unix().cmp(&other.date.to_unix())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Positive/fractional offsets must preserve local calendar boundaries in both directions.
    #[test]
    fn fixed_offset_month_and_weekday_boundaries_are_utc_instants() {
        let timestamp = |value| glib::DateTime::from_iso8601(value, None).unwrap().to_unix();
        for (expression, offset, after, expected) in [
            (
                "0 0 1 * *",
                19800,
                "2026-02-01T00:00:00Z",
                "2026-02-28T18:30:00Z",
            ),
            (
                "30 23 * * SUN",
                -18000,
                "2026-11-15T00:00:00Z",
                "2026-11-16T04:30:00Z",
            ),
            (
                "0 9 * * *",
                20700,
                "2026-11-15T00:00:00Z",
                "2026-11-15T03:15:00Z",
            ),
        ] {
            let rule = ScheduleRule::CronFixedOffset {
                expression: expression.into(),
                offset_seconds: offset,
            };
            let expected = timestamp(expected);
            assert_eq!(
                rule.next_after(timestamp(after)).unwrap(),
                Some(expected),
                "Forward occurrence must preserve the entered calendar rule"
            );
            assert_eq!(
                rule.previous_at(expected).unwrap(),
                Some(expected),
                "Reverse lookup is inclusive on the same real UTC instant"
            );
            assert!(rule.previous_at(expected - 1).unwrap().unwrap() < expected);
        }
    }
    /// Reopening, moving zones, and crossing DST must not move a saved job's UTC timing.
    #[test]
    fn captured_offset_is_stable_across_timezone_and_dst_changes() {
        let rule = ScheduleRule::CronFixedOffset {
            expression: "0 9 * * *".into(),
            offset_seconds: -18000,
        };
        let restored: ScheduleRule =
            serde_json::from_str(&serde_json::to_string(&rule).unwrap()).unwrap();
        let after = glib::DateTime::from_iso8601("2026-07-01T00:00:00Z", None)
            .unwrap()
            .to_unix();
        let next = restored.next_after(after).unwrap().unwrap();
        let utc = glib::DateTime::from_unix_utc(next).unwrap();
        assert_eq!(utc.hour(), 14);
        // Eastern summer time is UTC-4, so the fixed UTC-5 schedule appears
        // one hour later locally. Moving to UTC-6 instead displays 08:00.
        assert_eq!(
            utc.to_timezone(&glib::TimeZone::from_offset(-14400))
                .unwrap()
                .hour(),
            10
        );
        assert_eq!(
            utc.to_timezone(&glib::TimeZone::from_offset(-21600))
                .unwrap()
                .hour(),
            8
        );
        assert_eq!(
            restored.next_after(after).unwrap(),
            rule.next_after(after).unwrap()
        );
        for offset in [-86400, 86400, i32::MIN, i32::MAX] {
            assert!(
                ScheduleRule::CronFixedOffset {
                    expression: "0 9 * * *".into(),
                    offset_seconds: offset
                }
                .validate()
                .is_err()
            );
        }
        assert!(
            restored.next_after(i64::MAX).is_err(),
            "Overflow cannot produce an early or wrapped occurrence"
        );
    }
    /// Named-zone fixed-time schedules move through spring gaps and select the earlier fall-fold time.
    #[test]
    fn named_timezone_tracks_dst_transitions() {
        let timestamp = |value| glib::DateTime::from_iso8601(value, None).unwrap().to_unix();
        let spring = ScheduleRule::CronTimezone {
            expression: "30 2 * * *".into(),
            timezone: "America/New_York".into(),
        };
        assert_eq!(
            spring.next_after(timestamp("2026-03-08T05:00:00Z")).unwrap(),
            Some(timestamp("2026-03-08T07:00:00Z")),
            "A nonexistent 02:30 is moved to the first valid instant after the spring gap"
        );

        let fall = ScheduleRule::CronTimezone {
            expression: "30 1 * * *".into(),
            timezone: "America/New_York".into(),
        };
        let first = timestamp("2026-11-01T05:30:00Z");
        assert_eq!(
            fall.next_after(timestamp("2026-11-01T04:00:00Z")).unwrap(),
            Some(first),
            "The earlier occurrence of repeated 01:30 should be returned first"
        );
        assert_eq!(
            fall.next_after(first).unwrap(),
            Some(timestamp("2026-11-02T06:30:00Z")),
            "The repeated local time should not run twice for a fixed-time schedule"
        );
    }
    /// Leap days, weekday names, and strict boundaries must agree with actual UTC dates.
    #[test]
    fn cron_calendar_boundaries_and_interval_math() {
        let rule = ScheduleRule::CronUtc {
            expression: "0 9 * * MON-FRI".into(),
        };
        let friday = glib::DateTime::new(&glib::TimeZone::utc(), 2026, 11, 13, 9, 0, 0.)
            .unwrap()
            .to_unix();
        let monday = glib::DateTime::new(&glib::TimeZone::utc(), 2026, 11, 16, 9, 0, 0.)
            .unwrap()
            .to_unix();
        assert_eq!(rule.next_after(friday).unwrap(), Some(monday));
        assert_eq!(rule.previous_at(monday).unwrap(), Some(monday));
        let interval = ScheduleRule::Interval {
            seconds: 60,
            anchor: 100,
        };
        assert_eq!(interval.next_after(100).unwrap(), Some(160));
        assert_eq!(interval.previous_at(220).unwrap(), Some(220));
        assert!(
            ScheduleRule::Interval {
                seconds: 0,
                anchor: 100
            }
            .validate()
            .is_err()
        );
        let leap = ScheduleRule::CronUtc {
            expression: "0 0 29 2 *".into(),
        };
        let start = glib::DateTime::new(&glib::TimeZone::utc(), 2025, 3, 1, 0, 0, 0.)
            .unwrap()
            .to_unix();
        let next = glib::DateTime::from_unix_utc(leap.next_after(start).unwrap().unwrap()).unwrap();
        assert_eq!(
            (next.year(), next.month(), next.day_of_month()),
            (2028, 2, 29)
        );
    }

    /// A multi-year outage must yield a bounded backlog with explicit selection semantics.
    #[test]
    fn backlog_cap_selection_and_boundaries() {
        use super::super::configuration::{CatchUpSelection::*, MissedRunPolicy::*};
        let rule = ScheduleRule::Interval {
            seconds: 60,
            anchor: 0,
        };
        let newest = missed_occurrences(&rule, 0, 6000, All, Some(Newest), true, 50).unwrap();
        assert_eq!(newest.len(), 50);
        assert_eq!(newest[0], 3060);
        assert_eq!(newest[49], 6000);
        let regardless_of_saved_selection =
            missed_occurrences(&rule, 0, 6000, All, Some(Oldest), true, 50).unwrap();
        assert_eq!(regardless_of_saved_selection[0], 3060);
        assert_eq!(regardless_of_saved_selection[49], 6000);
        assert_eq!(
            missed_occurrences(&rule, 5900, 6000, Latest, None, true, 50).unwrap(),
            [6000]
        );
        assert!(
            missed_occurrences(&rule, 0, 6000, Skip, None, true, 50)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            missed_occurrences(&rule, 5940, 6000, Skip, None, false, 50).unwrap(),
            [6000]
        );
        assert_eq!(
            missed_occurrences(&rule, 0, 6000, All, Some(Newest), true, 2).unwrap(),
            [5940, 6000]
        );
        assert!(
            missed_occurrences(&rule, 6000, 5900, All, Some(Newest), true, 50)
                .unwrap()
                .is_empty()
        );
    }
}

/// Walks real minute instants, testing wall-clock multiples within each local day.
/// Missing DST minutes are skipped; repeated minutes run once in each offset.
fn daily_interval_occurrence(at: i64, minutes: u32, timezone: Option<&str>, forward: bool) -> Result<Option<i64>, String> {
    let zone = match timezone { Some(zone) => ScheduleTimezone::parse(zone)?, None => ScheduleTimezone::local() };
    let base = at.checked_sub(at.rem_euclid(60)).ok_or("Schedule timestamp overflow")?;
    let mut candidate = if forward { base.checked_add(60).ok_or("Schedule timestamp overflow")? } else { base };
    for _ in 0..4321 {
        let date = zone.at(candidate)?;
        let minute = date.hour() as u32 * 60 + date.minute() as u32;
        if minute % minutes == 0 { return Ok(Some(candidate)); }
        candidate = candidate.checked_add(if forward { 60 } else { -60 }).ok_or("Schedule timestamp overflow")?;
    }
    Err("Unable to resolve a daily interval occurrence".into())
}

#[cfg(test)]
mod daily_interval_tests {
    use super::*;
    /// A non-divisor interval resets at midnight, rather than carrying yesterday's phase.
    #[test]
    fn thirteen_minutes_includes_midnight_and_resets_daily() {
        let rule = ScheduleRule::DailyInterval { minutes: 13, timezone: Some("UTC".into()) };
        let midnight = glib::DateTime::from_iso8601("2026-11-17T00:00:00Z", None).unwrap().to_unix();
        assert_eq!(rule.previous_at(midnight).unwrap(), Some(midnight));
        assert_eq!(rule.next_after(midnight).unwrap(), Some(midnight + 13 * 60));
        assert_eq!(rule.previous_at(midnight + 86400 - 1).unwrap(), Some(midnight + 1430 * 60));
        assert_eq!(rule.next_after(midnight + 1430 * 60).unwrap(), Some(midnight + 86400));
        assert_eq!(rule.next_after(midnight + 86400).unwrap(), Some(midnight + 86400 + 13 * 60));
        // Reverse lookup powers catch-up. It must agree with forward lookup
        // across the shorter final gap and include occurrence zero exactly once.
        for minute in [0, 13, 26, 1430, 1440] {
            let at = midnight + minute * 60;
            assert_eq!(rule.previous_at(at).unwrap(), Some(at));
            assert_eq!(rule.next_after(at - 1).unwrap(), Some(at));
        }
    }
    /// DST gaps skip nonexistent wall times; both repeated offsets remain real occurrences.
    #[test]
    fn timezone_transitions_and_bounds() {
        let rule = ScheduleRule::DailyInterval { minutes: 60, timezone: Some("America/New_York".into()) };
        for (before, expected) in [("2026-03-08T01:00:00-05:00", "2026-03-08T03:00:00-04:00"), ("2026-11-01T01:00:00-04:00", "2026-11-01T01:00:00-05:00")] {
            let before = glib::DateTime::from_iso8601(before, None).unwrap().to_unix();
            let expected = glib::DateTime::from_iso8601(expected, None).unwrap().to_unix();
            assert_eq!(rule.next_after(before).unwrap(), Some(expected));
            assert_eq!(rule.previous_at(expected).unwrap(), Some(expected));
        }
        for minutes in [0, 1440, u32::MAX] {
            assert!(ScheduleRule::DailyInterval { minutes, timezone: None }.validate().is_err());
        }
    }
}

/// Uses bundled IANA rules for every named selection; system-local fallback supports OS-only identifiers.
#[derive(Clone)]
pub(crate) enum ScheduleTimezone {
    Named(chrono_tz::Tz),
    System(glib::TimeZone),
    Fixed(i32),
}
impl ScheduleTimezone {
    /// Parses the same identifiers offered by the dropdown, including legacy IANA aliases.
    pub(crate) fn parse(name: &str) -> Result<Self, String> {
        if let Some(offset) = name.strip_prefix("offset:") {
            let offset = offset.parse::<i32>().map_err(|_| "Invalid timezone offset")?;
            if !(-86399..=86399).contains(&offset) { return Err("Invalid timezone offset".into()); }
            return Ok(Self::Fixed(offset));
        }
        // Preserve numeric offsets written by earlier branch versions without
        // treating an unrecognized named zone as UTC.
        if let Ok(offset) = name.parse::<chrono::FixedOffset>() { return Ok(Self::Fixed(offset.local_minus_utc())); }
        name.parse::<chrono_tz::Tz>().map(Self::Named).map_err(|_| format!("Unknown timezone: {name}"))
    }
    /// Re-resolves the current OS timezone for each calculation rather than caching it at startup.
    pub(crate) fn local() -> Self {
        let zone = glib::TimeZone::local();
        Self::parse(zone.identifier().as_str()).unwrap_or(Self::System(zone))
    }
    /// Retains the user's chosen identifier when saving settings.
    pub(crate) fn identifier(&self) -> String {
        match self { Self::Named(zone) => zone.name().into(), Self::System(zone) => zone.identifier().to_string(), Self::Fixed(offset) => format!("offset:{offset}") }
    }
    /// Converts an instant for GTK display without asking GLib to parse a named timezone.
    pub(crate) fn at(&self, at: i64) -> Result<glib::DateTime, String> {
        let utc = glib::DateTime::from_unix_utc(at).map_err(|error| error.to_string())?;
        let zone = match self {
            Self::Named(zone) => {
                let date = zone.timestamp_opt(at, 0).single().ok_or("Invalid schedule timestamp")?;
                glib::TimeZone::from_offset(date.offset().fix().local_minus_utc())
            }
            Self::System(zone) => zone.clone(),
            Self::Fixed(offset) => glib::TimeZone::from_offset(*offset),
        };
        utc.to_timezone(&zone).map_err(|error| error.to_string())
    }
    /// Formats named-zone abbreviations from the same bundled rules used by execution.
    pub(crate) fn format(&self, at: i64, format: &str) -> Result<String, String> {
        match self {
            Self::Named(zone) => Ok(zone.timestamp_opt(at, 0).single().ok_or("Invalid schedule timestamp")?.format(format).to_string()),
            _ => self.at(at)?.format(format).map(|text| text.to_string()).map_err(|error| error.to_string()),
        }
    }
}
/// Delegates named-zone DST gaps/folds directly to Croner's Chrono backend.
fn named_cron_occurrence(expression: &str, timezone: &str, at: i64, forward: bool) -> Result<Option<i64>, String> {
    let zone = timezone.parse::<chrono_tz::Tz>().map_err(|_| format!("Unknown timezone: {timezone}"))?;
    let date = zone.timestamp_opt(at, 0).single().ok_or("Invalid schedule timestamp")?;
    let cron = super::parse_cron(expression)?;
    let occurrence = if forward { cron.find_next_occurrence(&date, false) } else { cron.find_previous_occurrence(&date, true) };
    occurrence.map(|date| Some(date.timestamp())).map_err(|error| error.to_string())
}

#[cfg(test)]
mod bundled_timezone_tests {
    use super::*;
    /// Every dropdown option must be usable by both validation and display without host tzdata.
    #[test]
    fn every_offered_timezone_validates_and_formats() {
        for zone in chrono_tz::TZ_VARIANTS {
            let selected = ScheduleTimezone::parse(zone.name()).unwrap();
            selected.at(1_800_000_000).unwrap();
            selected.format(1_800_000_000, "%Y-%m-%d %H:%M %Z").unwrap();
            ScheduleRule::CronTimezone { expression: "0 9 * * *".into(), timezone: zone.name().into() }.validate().unwrap();
        }
        assert!(ScheduleTimezone::parse("Not/A_Timezone").is_err());
    }
    /// IANA aliases and canonical names must produce the same runs and DST offsets.
    #[test]
    fn eastern_alias_matches_new_york_across_dst() {
        let stamp = |text| glib::DateTime::from_iso8601(text, None).unwrap().to_unix();
        let alias = ScheduleRule::CronTimezone { expression: "0 9 * * *".into(), timezone: "US/Eastern".into() };
        let canonical = ScheduleRule::CronTimezone { expression: "0 9 * * *".into(), timezone: "America/New_York".into() };
        for text in ["2026-03-07T00:00:00Z", "2026-03-08T00:00:00Z", "2026-11-01T00:00:00Z", "2026-11-02T00:00:00Z"] {
            let at = stamp(text);
            assert_eq!(alias.next_after(at).unwrap(), canonical.next_after(at).unwrap());
            assert_eq!(alias.previous_at(at).unwrap(), canonical.previous_at(at).unwrap());
            assert_eq!(ScheduleTimezone::parse("US/Eastern").unwrap().format(at, "%H:%M %Z").unwrap(), ScheduleTimezone::parse("America/New_York").unwrap().format(at, "%H:%M %Z").unwrap());
            let a = ScheduleRule::DailyInterval { minutes: 13, timezone: Some("US/Eastern".into()) };
            let c = ScheduleRule::DailyInterval { minutes: 13, timezone: Some("America/New_York".into()) };
            assert_eq!(a.next_after(at).unwrap(), c.next_after(at).unwrap());
            assert_eq!(a.previous_at(at).unwrap(), c.previous_at(at).unwrap());
        }
        let restored: ScheduleRule = serde_json::from_str(&serde_json::to_string(&alias).unwrap()).unwrap();
        restored.validate().unwrap();
    }
    /// Phoenix and Denver share a winter offset but differ during summer; never apply blanket DST.
    #[test]
    fn regional_dst_rules_remain_distinct() {
        let stamp = |text| glib::DateTime::from_iso8601(text, None).unwrap().to_unix();
        let phoenix = ScheduleTimezone::parse("America/Phoenix").unwrap();
        let denver = ScheduleTimezone::parse("America/Denver").unwrap();
        assert_eq!(phoenix.at(stamp("2026-01-15T12:00:00Z")).unwrap().utc_offset(), denver.at(stamp("2026-01-15T12:00:00Z")).unwrap().utc_offset());
        assert_ne!(phoenix.at(stamp("2026-07-15T12:00:00Z")).unwrap().utc_offset(), denver.at(stamp("2026-07-15T12:00:00Z")).unwrap().utc_offset());
        assert_eq!(ScheduleTimezone::parse("UTC").unwrap().at(stamp("2026-07-15T12:00:00Z")).unwrap().utc_offset().as_seconds(), 0);
    }
}

#[cfg(test)]
mod clock_boundary_tests {
    use super::*;

    /// POSIX represents the leap-second boundary without a separate minute slot.
    #[test]
    fn repeated_posix_second_at_2016_leap_second_does_not_repeat_midnight() {
        let midnight = 1_483_228_800;
        for rule in [
            ScheduleRule::CronUtc { expression: "* * * * *".into() },
            ScheduleRule::DailyInterval { minutes: 1, timezone: Some("UTC".into()) },
        ] {
            for (since, now, expected) in [
                (midnight - 1, midnight - 1, vec![]),
                (midnight - 1, midnight, vec![midnight]),
                (midnight, midnight - 1, vec![]),
                (midnight, midnight, vec![]),
                (midnight, midnight + 60, vec![midnight + 60]),
            ] {
                assert_eq!(missed_occurrences(&rule, since, now,
                    crate::scheduler::configuration::MissedRunPolicy::All, None, true, 50).unwrap(), expected);
            }
        }
    }

    /// Catch-up walks backward while live scheduling walks forward. Both must
    /// identify exactly the same occurrences across DST gaps and folds.
    #[test]
    fn dst_recovery_matches_live_occurrences() {
        use crate::scheduler::configuration::MissedRunPolicy;
        for (zone, start, expression) in [
            ("America/New_York", "2026-03-07T00:00:00Z", "30 2 * * *"),
            ("America/New_York", "2026-10-31T00:00:00Z", "30 1 * * *"),
            ("Australia/Lord_Howe", "2026-10-03T00:00:00Z", "15 2 * * *"),
        ] {
            let start = glib::DateTime::from_iso8601(start, None).unwrap().to_unix();
            for rule in [
                ScheduleRule::CronTimezone { expression: expression.into(), timezone: zone.into() },
                ScheduleRule::DailyInterval { minutes: 180, timezone: Some(zone.into()) },
            ] {
                let end = start + 3 * 86400;
                let live = missed_occurrences(&rule, start, end, MissedRunPolicy::All, None, false, 50).unwrap();
                assert!(!live.is_empty());
                let recovered = missed_occurrences(&rule, start, end, MissedRunPolicy::All, None, true, 50).unwrap();
                assert_eq!(live, recovered, "Live and recovered dates differ for {rule:?}");
            }
        }
    }

    /// Windows takes the zone from its own settings and does not read IANA names from `TZ`, so the
    /// schedule is checked against the zone of the machine, in winter and in summer.
    #[cfg(windows)]
    #[test]
    fn local_schedule_uses_current_system_zone() {
        let zone = glib::TimeZone::local();
        let local = ScheduleRule::CronLocal { expression: "0 9 * * *".into() };
        for after in ["2026-01-15T00:00:00Z", "2026-07-15T00:00:00Z"] {
            let after = glib::DateTime::from_iso8601(after, None).unwrap().to_unix();
            let today = glib::DateTime::from_unix_utc(after).unwrap().to_timezone(&zone).unwrap();
            let expected = [today.clone(), today.add_days(1).unwrap()]
                .iter()
                .map(|day| glib::DateTime::new(&zone, day.year(), day.month(), day.day_of_month(), 9, 0, 0.0).unwrap().to_unix())
                .find(|at| *at > after);
            assert_eq!(local.next_after(after).unwrap(), expected);
        }
    }

    /// Launch isolated processes so exercising OS-local lookup cannot change another test's timezone.
    #[cfg(not(windows))]
    #[test]
    fn local_schedule_uses_current_system_zone() {
        const CASE: &str = "AKHSIA_TEST_ZONE_CASE";
        if let Ok(expected) = std::env::var(CASE) {
            let midnight = 1_483_228_800;
            let local = ScheduleRule::CronLocal { expression: "0 9 * * *".into() };
            assert_eq!(local.next_after(midnight).unwrap(), Some(midnight + expected.parse::<i64>().unwrap() * 3600));
            return;
        }
        for (zone, utc_hour) in [("America/New_York", "14"), ("America/Chicago", "15"), ("UTC", "9")] {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "scheduler::recurrence::clock_boundary_tests::local_schedule_uses_current_system_zone"])
                .env("TZ", zone).env(CASE, utc_hour).status().unwrap();
            assert!(status.success(), "Local schedule failed for {zone}");
        }
    }
}
