//! Calendar and elapsed-time occurrence calculation with an explicit UTC contract.

use croner::{CivilDateTime, CronDateTime, Resolution, Weekday, errors::CronError};
use relm4::gtk::glib;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

/// Persisted schedule semantics; UTC cron does not change when the computer moves zones.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum ScheduleRule {
    CronUtc { expression: String },
    Interval { seconds: i64, anchor: i64 },
    Once { at: i64 },
}

impl ScheduleRule {
    /// Rejects unsupported expressions and unsafe interval arithmetic before persistence.
    pub(crate) fn validate(&self) -> Result<(), String> {
        match self {
            Self::CronUtc { expression } => {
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
            Self::CronUtc { expression } => {
                format!("{} (UTC)", super::parse_cron(expression)?.describe())
            }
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
        && (matches!(policy, MissedRunPolicy::Latest)
            || matches!(selection, Some(CatchUpSelection::Newest)));
    if catch_up && matches!(policy, MissedRunPolicy::All) && selection.is_none() {
        return Err("Missing catch-up selection policy".into());
    }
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

#[cfg(test)]
mod tests {
    use super::*;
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
        let oldest = missed_occurrences(&rule, 0, 6000, All, Some(Oldest), true, 50).unwrap();
        assert_eq!(oldest[0], 60);
        assert_eq!(oldest[49], 3000);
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
