//! The words for when a message was written and how long it took.

use std::time::{Duration, SystemTime};

use chrono::{DateTime, Datelike, Local};

use crate::assistant::gates::Moment;
use crate::assistant::times::{ItemTimes, TurnTook};
use crate::formatting::{ClockText, clock_text};

/// How long a time is told as how long ago it was.
const AGO_FOR: Duration = Duration::from_secs(3600);
const MINUTE_MS: i64 = 60_000;

/// What the user wants to see. Both are off until switched on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Showing {
    pub(super) timestamps: bool,
    pub(super) durations: bool,
}

fn local(at: SystemTime) -> DateTime<Local> {
    at.into()
}

/// "1 minute ago" and so on for an age of one minute up to an hour.
pub(crate) fn minutes_ago(seconds: i64) -> Option<String> {
    let minutes = (60..3600).contains(&seconds).then_some(seconds / 60)?;
    Some(format!("{minutes} minute{} ago", if minutes == 1 { "" } else { "s" }))
}

fn stamp(at: DateTime<Local>, now: DateTime<Local>) -> String {
    let age = (now - at).num_seconds();
    // A clock that was set back makes a message look as if it were yet to come.
    if age < 60 {
        return "just now".to_owned();
    }
    minutes_ago(age).unwrap_or_else(|| {
        let style = if at.date_naive() == now.date_naive() {
            ClockText::Time
        } else if at.year() == now.year() {
            ClockText::DateThisYear
        } else {
            ClockText::Date
        };
        clock_text(&at, style)
    })
}

/// How long until the words for `at` change: with each minute at first, and when the day ends after that.
fn changes_in(at: DateTime<Local>, now: DateTime<Local>) -> Option<Duration> {
    let age = (now - at).num_milliseconds();
    if age < AGO_FOR.as_millis() as i64 {
        let left = if age < 0 { MINUTE_MS - age } else { MINUTE_MS - age % MINUTE_MS };
        return Duration::from_millis(left as u64).into();
    }
    if at.date_naive() != now.date_naive() {
        return None;
    }
    let midnight = now.date_naive().succ_opt()?.and_hms_opt(0, 0, 0)?.and_local_timezone(Local).earliest()?;
    (midnight - now).to_std().ok()
}

/// How long until any of the times shown reads differently.
pub(super) fn next_change(times: impl Iterator<Item = ItemTimes>, now: Moment) -> Option<Duration> {
    let now = local(now.wall);
    times.filter_map(|times| changes_in(local(times.at.wall), now)).min()
}

/// A duration in whole seconds, such as "42s", "4m 12s" or "1h 0m 5s".
pub(super) fn duration(took: Duration) -> String {
    let seconds = took.as_secs();
    match (seconds / 3600, seconds / 60 % 60, seconds % 60) {
        (0, 0, 0) => "under 1s".to_owned(),
        (0, 0, seconds) => format!("{seconds}s"),
        (0, minutes, seconds) => format!("{minutes}m {seconds}s"),
        (hours, minutes, seconds) => format!("{hours}h {minutes}m {seconds}s"),
    }
}

/// The times of a message in a copy of it. They are written out, as "5 minutes ago" says nothing later on.
pub(super) fn copied(times: &ItemTimes, showing: Showing) -> Option<String> {
    let shown: Vec<String> = [
        showing.timestamps.then(|| clock_text(&local(times.at.wall), ClockText::Full)),
        times.took().filter(|took| showing.durations && took.as_secs() > 0).map(|took| format!("took {}", duration(took))),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!shown.is_empty()).then(|| shown.join(" · "))
}

/// What is shown at a message, and the tooltip of it. `None` when there is nothing to show.
pub(super) fn item(times: &ItemTimes, showing: Showing, now: Moment) -> Option<(String, String)> {
    // Next to nothing is not worth telling.
    let took = times.took().filter(|took| took.as_secs() > 0);
    let shown: Vec<String> = [
        showing.timestamps.then(|| stamp(local(times.at.wall), local(now.wall))),
        took.filter(|_| showing.durations).map(|took| format!("took {}", duration(took))),
    ]
    .into_iter()
    .flatten()
    .collect();
    if shown.is_empty() {
        return None;
    }
    let full = |at: Moment| clock_text(&local(at.wall), ClockText::Full);
    let mut tooltip = full(times.at);
    if let (Some(took), Some(began), Some(ended)) = (took, times.began, times.ended) {
        // A tool may have waited for approval first, which its duration leaves out.
        let asked = if full(began) == tooltip { String::new() } else { format!("Requested: {tooltip}\n") };
        tooltip = format!("{asked}Started: {}\nFinished: {}\nTook: {}", full(began), full(ended), duration(took));
    }
    Some((shown.join(" · "), tooltip))
}

fn with_waiting(total: String, waited: Duration) -> String {
    if waited.as_secs() == 0 { total } else { format!("{total} · {} waiting for you", duration(waited)) }
}

/// The line at the end of a turn.
pub(super) fn turn(took: TurnTook) -> String {
    with_waiting(format!("Turn took {}", duration(took.total)), took.waited)
}

/// How long the running turn has taken.
pub(super) fn running(took: TurnTook) -> String {
    // Counts from nothing, where "under 1s" would only flash by.
    let total = if took.total.as_secs() == 0 { "0s".to_owned() } else { duration(took.total) };
    with_waiting(total, took.waited)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(day: u32, hour: u32, minute: u32, second: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 6, day, hour, minute, second).unwrap()
    }

    #[test]
    fn a_time_is_told_as_how_long_ago_for_an_hour_and_then_as_the_time() {
        let then = at(10, 14, 0, 0);
        assert_eq!(stamp(then, at(10, 13, 59, 0)), "just now", "the clock was set back");
        assert_eq!(stamp(then, at(10, 14, 0, 59)), "just now");
        assert_eq!(stamp(then, at(10, 14, 1, 0)), "1 minute ago");
        assert_eq!(stamp(then, at(10, 14, 5, 30)), "5 minutes ago");
        assert_eq!(stamp(then, at(10, 14, 59, 59)), "59 minutes ago");
        let today = stamp(then, at(10, 15, 0, 0));
        assert!(!today.contains("ago") && !today.contains("Jun"), "{today}");
        let tomorrow = stamp(then, at(11, 15, 0, 0));
        assert!(tomorrow.contains("Jun 10") && !tomorrow.contains("2026"), "{tomorrow}");
        let next_year = stamp(then, Local.with_ymd_and_hms(2027, 1, 1, 9, 0, 0).unwrap());
        assert!(next_year.contains("2026"), "{next_year}");
    }

    #[test]
    fn it_is_known_when_the_words_change_next() {
        let then = at(10, 14, 0, 0);
        assert_eq!(changes_in(then, at(10, 14, 0, 20)), Some(Duration::from_secs(40)));
        assert_eq!(changes_in(then, at(10, 14, 59, 50)), Some(Duration::from_secs(10)));
        assert_eq!(changes_in(then, at(10, 23, 0, 0)), Some(AGO_FOR), "the date is added at midnight");
        assert_eq!(changes_in(then, at(11, 9, 0, 0)), None);
    }

    #[test]
    fn the_tooltip_adds_up_for_a_tool_that_waited_for_approval() {
        let start = Moment::now();
        let after = |seconds| Moment { steady: start.steady + Duration::from_secs(seconds), wall: start.wall + Duration::from_secs(seconds) };
        let showing = Showing { timestamps: true, durations: true };
        let tool = ItemTimes { at: start, began: Some(after(10)), ended: Some(after(13)) };
        let (text, tooltip) = item(&tool, showing, after(70)).unwrap();
        assert_eq!(text, "1 minute ago · took 3s");
        let starts: Vec<&str> = tooltip.lines().filter_map(|line| line.split(':').next()).collect();
        assert_eq!(starts, ["Requested", "Started", "Finished", "Took"], "{tooltip}");
        let response = ItemTimes { at: start, began: Some(start), ended: Some(after(3)) };
        assert!(item(&response, showing, after(70)).unwrap().1.starts_with("Started: "));
        assert!(item(&response, Showing::default(), after(70)).is_none());
        // In a copy the time is written out, however recent it is.
        let full = clock_text(&local(start.wall), ClockText::Full);
        assert_eq!(copied(&response, showing), Some(format!("{full} · took 3s")));
        assert_eq!(copied(&response, Showing { timestamps: true, durations: false }), Some(full));
        assert_eq!(copied(&response, Showing::default()), None);
    }

    #[test]
    fn durations_are_short_and_waiting_is_told_apart() {
        for (seconds, text) in [(0, "under 1s"), (42, "42s"), (252, "4m 12s"), (3605, "1h 0m 5s")] {
            assert_eq!(duration(Duration::from_secs(seconds)), text);
        }
        let took = |total, waited| TurnTook { total: Duration::from_secs(total), waited: Duration::from_secs(waited) };
        assert_eq!(turn(took(665, 602)), "Turn took 11m 5s · 10m 2s waiting for you");
        assert_eq!(turn(took(9, 0)), "Turn took 9s");
        assert_eq!(running(took(0, 0)), "0s");
        assert_eq!(running(took(75, 5)), "1m 15s · 5s waiting for you");
    }
}
