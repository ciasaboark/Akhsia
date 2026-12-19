//! Usage analytics sent to PostHog, when the user has allowed it.
//!
//! Nothing is sent unless the user turned on "Send analytics" in the preferences. Events say only that something
//! happened, how long it took and how big it was, as counts, durations and a few fixed words: never the names or
//! contents of reports, queries, connections or files. Every event also says the version and operating system. They carry the analytics ID,
//! a random number that says nothing about the user and that the user can replace. The address of the computer is
//! neither kept nor used to guess a location. Builds made for development send nothing, like crash reports.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use posthog::{ClientOptionsBuilder, Event};
use serde_json::{Value, json};

use crate::app_settings::{AnalyticsSettings, AppSettings};

/// When the program started, for how long it ran and how long it took to be ready.
static STARTED: OnceLock<Instant> = OnceLock::new();

/// Notes the moment the program started. Called first thing in `main`.
pub(crate) fn mark_started() {
    let _ = STARTED.set(Instant::now());
}

/// How long ago the program started.
fn since_started() -> Duration {
    STARTED.get().map_or(Duration::ZERO, Instant::elapsed)
}

/// How long the user may be away from every window of the program and still be counted as having stayed.
const ACTIVE_GRACE: Duration = Duration::from_secs(15);
/// An active stretch shorter than this is not worth an event.
const MIN_ACTIVE: Duration = Duration::from_secs(1);
/// How often to look whether the user has been away for good.
const ACTIVE_CHECK: Duration = Duration::from_secs(5);

/// Identifies the project. It only lets a program send to the project, not read from it, so it is not a secret.
const PROJECT_KEY: &str = "phc_ojXRQvqE7sBi67Vz5MmrkRnT2vFAeyhCgBRwVFqYoN4k";

/// Sent as the address of every event, in place of the real one.
const NO_ADDRESS: &str = "0.0.0.0";

/// Analytics while it is on: the client, and the analytics ID its events carry.
struct Running {
    client: posthog::Client,
    tracking_id: String,
}

static CLIENT: Mutex<Option<Running>> = Mutex::new(None);

/// Turns analytics on or off, or changes its ID, to match what the user allows. Calling it again with the same
/// settings does nothing. Turning it on says that the program started.
pub(crate) fn apply(settings: &AnalyticsSettings) {
    let Ok(mut running) = CLIENT.lock() else { return };
    let allowed = settings.enabled && crate::crash_reporting::sends_from_this_build();
    let unchanged = match running.as_ref() {
        Some(current) => allowed && current.tracking_id == settings.tracking_id,
        None => !allowed,
    };
    if unchanged {
        return;
    }
    if let Some(old) = running.take() {
        old.client.shutdown();
    }
    if !allowed {
        return;
    }
    let Some(client) = new_client() else { return };
    let tracking_id = settings.tracking_id.clone();
    client.capture(event("app_started", &tracking_id, json!({})));
    *running = Some(Running { client, tracking_id });
}

/// Sends an event, if analytics is on. `properties` is a JSON object of counts, durations and fixed words.
pub(crate) fn track(name: &str, properties: Value) {
    let Ok(running) = CLIENT.lock() else { return };
    if let Some(running) = running.as_ref() {
        running.client.capture(event(name, &running.tracking_id, properties));
    }
}

/// Says what kind of computer the program runs on, in terms too coarse to tell one computer from another. It has to
/// wait until GTK is started, because the versions of the libraries cannot be asked before that.
pub(crate) fn environment_snapshot() {
    track("environment", environment());
}

/// What the computer and the libraries are like.
fn environment() -> Value {
    json!({
        "cpu_cores": std::thread::available_parallelism().map_or(0, std::num::NonZero::get),
        "memory_gb": memory_bucket(),
        "gtk_version": format!(
            "{}.{}",
            relm4::gtk::major_version(),
            relm4::gtk::minor_version()
        ),
        "adw_version": format!(
            "{}.{}",
            relm4::adw::major_version(),
            relm4::adw::minor_version()
        ),
    })
}

/// The size of the memory, as one of a few ranges.
fn memory_bucket() -> &'static str {
    #[cfg(target_os = "linux")]
    {
        let kib = std::fs::read_to_string("/proc/meminfo").ok().and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("MemTotal:"))
                .and_then(|rest| rest.split_whitespace().next()?.parse::<u64>().ok())
        });
        return match kib.map(|kib| kib / (1024 * 1024)) {
            None => "unknown",
            Some(0..4) => "under 4",
            Some(4..8) => "4 to 8",
            Some(8..16) => "8 to 16",
            Some(16..32) => "16 to 32",
            Some(_) => "32 or more",
        };
    }
    #[allow(unreachable_code)]
    "unknown"
}

/// Says which optional features are on. Sent when analytics is turned on, and at the start if it already was.
pub(crate) fn settings_snapshot(settings: &AppSettings) {
    track(
        "settings_snapshot",
        json!({
            "scheduler_enabled": settings.scheduler.enabled,
            "tray_enabled": settings.scheduler.tray_enabled,
            "start_at_login": settings.scheduler.start_at_login,
            "connection_count": settings.connection_profiles.len(),
        }),
    );
}

/// Says how long the program took to be ready for use.
pub(crate) fn startup_ready() {
    // GTK can be asked for its version only once it has started.
    log::info!(
        "Ready in {} ms, with GTK {}.{}.{} and libadwaita {}.{}.{}",
        millis(since_started()),
        relm4::gtk::major_version(),
        relm4::gtk::minor_version(),
        relm4::gtk::micro_version(),
        relm4::adw::major_version(),
        relm4::adw::minor_version(),
        relm4::adw::micro_version(),
    );
    environment_snapshot();
    track("startup_ready", json!({ "duration_ms": millis(since_started()) }));
}

/// A duration in whole milliseconds.
pub(crate) fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

/// A size, as one of a few ranges.
pub(crate) fn size_bucket(bytes: u64) -> &'static str {
    match bytes {
        0..102_400 => "under 100 KB",
        102_400..1_048_576 => "100 KB to 1 MB",
        1_048_576..10_485_760 => "1 to 10 MB",
        10_485_760..104_857_600 => "10 to 100 MB",
        _ => "100 MB or more",
    }
}

/// How many rows, as one of a few ranges.
pub(crate) fn row_bucket(rows: usize) -> &'static str {
    match rows {
        0 => "none",
        1..100 => "under 100",
        100..1_000 => "100 to 1,000",
        1_000..10_000 => "1,000 to 10,000",
        10_000..100_000 => "10,000 to 100,000",
        _ => "100,000 or more",
    }
}

/// What the user was doing, as far as the program can tell: how long a stretch of use lasted, with short
/// absences from the windows of the program counted as part of it.
#[derive(Debug, Default)]
struct Activity {
    /// When the current stretch began.
    start: Option<Instant>,
    /// When the program lost the focus, if it has not got it back yet.
    left_at: Option<Instant>,
    /// All stretches that are over.
    total: Duration,
}

impl Activity {
    /// The program, in any of its windows, gained or lost the focus. Returns a stretch that ended, if one did.
    fn focus(&mut self, now: Instant, focused: bool) -> Option<Duration> {
        if focused {
            match (self.start, self.left_at) {
                // Never left, or back soon enough: the stretch goes on.
                (Some(_), None) => None,
                (Some(_), Some(left)) if now.duration_since(left) <= ACTIVE_GRACE => {
                    self.left_at = None;
                    None
                }
                // Away too long: that stretch ended when the user left, and another begins.
                (Some(_), Some(left)) => {
                    let ended = self.end(left);
                    self.start = Some(now);
                    ended
                }
                (None, _) => {
                    self.start = Some(now);
                    self.left_at = None;
                    None
                }
            }
        } else {
            if self.start.is_some() && self.left_at.is_none() {
                self.left_at = Some(now);
            }
            None
        }
    }

    /// Looks whether the user has been away for good. Returns the stretch that ended, if it did.
    fn check(&mut self, now: Instant) -> Option<Duration> {
        let left = self.left_at?;
        (now.duration_since(left) > ACTIVE_GRACE).then(|| self.end(left)).flatten()
    }

    /// The program is ending: the stretch in progress ends now, or when the user left.
    fn finish(&mut self, now: Instant) -> Option<Duration> {
        let end = self.left_at.unwrap_or(now);
        self.end(end)
    }

    /// Ends the current stretch at `end`, and returns how long it was, if it was worth noting.
    fn end(&mut self, end: Instant) -> Option<Duration> {
        let start = self.start.take()?;
        self.left_at = None;
        let length = end.saturating_duration_since(start);
        self.total += length;
        (length >= MIN_ACTIVE).then_some(length)
    }
}

static ACTIVITY: Mutex<Activity> = Mutex::new(Activity { start: None, left_at: None, total: Duration::ZERO });

/// Sends an event for a stretch of use that ended.
fn track_active(length: Option<Duration>) {
    if let Some(length) = length {
        track("active_session", json!({ "duration_s": length.as_secs() }));
    }
}

/// Follows whether any window of the program has the focus, so that moving between the windows is one stretch of use.
pub(crate) fn follow_focus(application: &relm4::gtk::Application) {
    use relm4::gtk::glib;
    use relm4::gtk::prelude::*;

    fn any_active(application: &relm4::gtk::Application) -> bool {
        application.windows().iter().any(|window| window.is_active())
    }
    fn update(application: &relm4::gtk::Application) {
        let ended = ACTIVITY.lock().ok().and_then(|mut activity| activity.focus(Instant::now(), any_active(application)));
        track_active(ended);
    }
    fn watch(window: &relm4::gtk::Window, application: &relm4::gtk::Application) {
        let application = application.clone();
        window.connect_is_active_notify(move |_| update(&application));
    }

    for window in application.windows() {
        watch(&window, application);
    }
    application.connect_window_added(|application, window| watch(window, application));
    application.connect_window_removed(|application, _| update(application));
    glib::timeout_add_seconds_local(
        u32::try_from(ACTIVE_CHECK.as_secs()).unwrap_or(5),
        || {
            let ended = ACTIVITY.lock().ok().and_then(|mut activity| activity.check(Instant::now()));
            track_active(ended);
            glib::ControlFlow::Continue
        },
    );
}

/// A property's value with its text redacted, in lists and objects too. Numbers and switches are kept as they are.
/// The properties added for PostHog and for every event, which the program sets itself, are added afterwards.
fn redacted(value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(crate::redaction::for_analytics(&text)),
        Value::Array(items) => Value::Array(items.into_iter().map(redacted).collect()),
        Value::Object(map) => Value::Object(map.into_iter().map(|(key, value)| (key, redacted(value))).collect()),
        other => other,
    }
}

/// Makes an event that carries the analytics ID, the version and the operating system, and no address.
fn event(name: &str, tracking_id: &str, properties: Value) -> Event {
    let mut event = Event::new(name, tracking_id);
    if let Value::Object(properties) = properties {
        for (key, value) in properties {
            let _ = event.insert_prop(key, redacted(value));
        }
    }
    // PostHog takes the address of the sender for the event unless the event brings one, so it brings one that
    // names no one. Turning off the GeoIP lookup alone would still keep the real address.
    let _ = event.insert_prop("$ip", NO_ADDRESS);
    let _ = event.insert_prop("version", env!("CARGO_PKG_VERSION"));
    let _ = event.insert_prop("os", std::env::consts::OS);
    event
}

/// Sends what is still waiting. Called when the program ends, so the last events are not lost.
pub(crate) fn finish() {
    let (ended, active) = ACTIVITY.lock().map_or((None, Duration::ZERO), |mut activity| {
        let ended = activity.finish(Instant::now());
        (ended, activity.total)
    });
    track_active(ended);
    track(
        "app_session",
        json!({ "duration_s": since_started().as_secs(), "active_duration_s": active.as_secs() }),
    );
    if let Ok(mut running) = CLIENT.lock()
        && let Some(running) = running.take()
    {
        running.client.shutdown();
    }
}

/// Makes the connection to PostHog, or `None` if it cannot be made.
fn new_client() -> Option<posthog::Client> {
    // The connection library leaves the choice of encryption provider to the program.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let options = ClientOptionsBuilder::default()
        .api_key(PROJECT_KEY.to_string())
        .disable_geoip(true)
        // Closing the program or turning analytics off must not wait long on a slow connection.
        .shutdown_timeout_ms(3_000)
        .build()
        .ok()?;
    Some(posthog::client(options))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_replace_the_address_of_the_sender() {
        let event = event("app_started", "7b0f4a56-1f0a-4a47-9d52-2a3f6f5c8b11", json!({}));
        assert_eq!(event.properties().get("$ip"), Some(&serde_json::json!(NO_ADDRESS)));
    }

    #[test]
    fn the_words_the_program_sends_arrive_as_they_are_and_text_is_redacted() {
        // A connection named like one of the words the program sends does not take it out.
        crate::redaction::remember_name("odbc");
        crate::redaction::remember_name("Failed Report");
        let mut words: Vec<&str> = vec!["odbc", "sqlite", "ok", "failed", "cancelled", "interactive", "scheduled", "network", "database file missing", "other", "4.14", "1.7", "unknown", "under 4", "4 to 8", "32 or more"];
        words.extend([0, 1, 99, 10_000, 1_000_000].map(row_bucket));
        words.extend([0, 1_000, 1_000_000, 100_000_000, 10_000_000_000].map(size_bucket));
        for word in words {
            let event = event("test_event", "7b0f4a56-1f0a-4a47-9d52-2a3f6f5c8b11", json!({ "value": word, "list": [word], "nested": { "inner": word } }));
            let properties = event.properties();
            assert_eq!(properties.get("value"), Some(&json!(word)), "{word}");
            assert_eq!(properties.get("list"), Some(&json!([word])), "{word}");
            assert_eq!(properties.get("nested"), Some(&json!({ "inner": word })), "{word}");
        }
        let event = event(
            "test_event",
            "7b0f4a56-1f0a-4a47-9d52-2a3f6f5c8b11",
            json!({ "count": 12, "on": true, "note": "saved to /home/jordan/pay.akh with PWD=hunter2", "durations": [1, 2] }),
        );
        let properties = event.properties();
        assert_eq!(properties.get("count"), Some(&json!(12)));
        assert_eq!(properties.get("on"), Some(&json!(true)));
        assert_eq!(properties.get("durations"), Some(&json!([1, 2])));
        assert_eq!(properties.get("note"), Some(&json!("saved to <path> with PWD=REDACTED_PASSWORD")));
        assert_eq!(properties.get("$ip"), Some(&json!(NO_ADDRESS)));
        assert_eq!(properties.get("version"), Some(&json!(env!("CARGO_PKG_VERSION"))));
        assert_eq!(properties.get("os"), Some(&json!(std::env::consts::OS)));
    }

    #[test]
    fn tests_never_send_analytics() {
        apply(&AnalyticsSettings { enabled: true, tracking_id: "7b0f4a56-1f0a-4a47-9d52-2a3f6f5c8b11".to_string(), ..Default::default() });
        assert!(CLIENT.lock().unwrap().is_none());
    }

    #[test]
    fn moving_between_windows_is_one_stretch_of_use() {
        let t0 = Instant::now();
        let at = |seconds| t0 + Duration::from_secs(seconds);
        let mut activity = Activity::default();
        assert_eq!(activity.focus(at(0), true), None);
        // The main window loses the focus and the scheduler window gets it a moment later, and so on.
        assert_eq!(activity.focus(at(60), false), None);
        assert_eq!(activity.focus(at(62), true), None);
        assert_eq!(activity.focus(at(120), false), None);
        assert_eq!(activity.focus(at(130), true), None);
        assert_eq!(activity.check(at(140)), None);
        assert_eq!(activity.finish(at(200)), Some(Duration::from_secs(200)));
    }

    #[test]
    fn an_absence_over_the_grace_time_ends_the_stretch_where_the_user_left() {
        let t0 = Instant::now();
        let at = |seconds| t0 + Duration::from_secs(seconds);
        let mut activity = Activity::default();
        activity.focus(at(0), true);
        activity.focus(at(100), false);
        assert_eq!(activity.check(at(110)), None);
        assert_eq!(activity.check(at(116)), Some(Duration::from_secs(100)));
        // Nothing is counted for the time away, and the next stretch starts when the user comes back.
        activity.focus(at(500), true);
        assert_eq!(activity.finish(at(530)), Some(Duration::from_secs(30)));
        assert_eq!(activity.total, Duration::from_secs(130));
    }

    #[test]
    fn coming_back_after_the_grace_time_starts_a_new_stretch() {
        let t0 = Instant::now();
        let at = |seconds| t0 + Duration::from_secs(seconds);
        let mut activity = Activity::default();
        activity.focus(at(0), true);
        activity.focus(at(50), false);
        assert_eq!(activity.focus(at(100), true), Some(Duration::from_secs(50)));
        assert_eq!(activity.finish(at(110)), Some(Duration::from_secs(10)));
    }

    #[test]
    fn very_short_stretches_are_not_reported_but_are_counted() {
        let t0 = Instant::now();
        let mut activity = Activity::default();
        activity.focus(t0, true);
        assert_eq!(activity.finish(t0 + Duration::from_millis(400)), None);
        assert_eq!(activity.total, Duration::from_millis(400));
    }

    #[test]
    fn sizes_and_row_counts_are_put_in_ranges() {
        assert_eq!(size_bucket(5_000), "under 100 KB");
        assert_eq!(size_bucket(5_000_000), "1 to 10 MB");
        assert_eq!(row_bucket(0), "none");
        assert_eq!(row_bucket(250), "100 to 1,000");
        assert_eq!(row_bucket(5_000_000), "100,000 or more");
    }
}
