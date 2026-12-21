//! Reporting crashes to the developers, when the user has allowed it.
//!
//! Nothing is sent unless the user turned on "Send analytics" in the preferences. What is sent is a crash or an
//! unexpected error, the version, the operating system and where in the program it happened. The user's name, the
//! name of the computer and the folders under the user's home are taken out of it first, and no reports, queries,
//! connections or files are ever attached. Each report carries the analytics ID, a random number that says nothing
//! about the user and that the user can replace.
//!
//! Builds made for development send nothing, whatever the preference says, unless `AKHSIA_SENTRY=1` is set to try it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sentry::protocol::{DebugImage, Event, Frame, Stacktrace, User};

use crate::app_settings::AnalyticsSettings;

/// Where reports go. The address only lets a program send to the project, not read from it, so it is not a secret.
const DSN: &str = "https://c135aedd7c543e1afee6ef68d0e2a690@o4504640048398336.ingest.us.sentry.io/4512487845462016";

/// How long to wait for a report to leave when reporting is turned off or the program ends.
const FLUSH_TIMEOUT: Duration = Duration::from_secs(2);

/// The longest message kept of an error, in characters: a message can carry text from what the program was working
/// on, so only the start of it is useful and safe to send.
const MAX_MESSAGE_CHARS: usize = 200;

/// Stands in for the user's home folder.
const HOME_PLACEHOLDER: &str = "~";
/// Stands in for the user's name wherever it still appears.
const USER_PLACEHOLDER: &str = "<user>";
/// A name shorter than this is too likely to be part of other words to be taken out of a text.
const MIN_USER_NAME_CHARS: usize = 3;

/// Reporting while it is on: the connection to Sentry, kept open, and the analytics ID the reports carry.
struct Running {
    _guard: sentry::ClientInitGuard,
    tracking_id: String,
}

static CLIENT: Mutex<Option<Running>> = Mutex::new(None);

/// Set once the assistant has been on while the program runs. A message could then repeat something said to it or by
/// it, so reports carry no error or panic text. It stays set: what was said may still be in memory.
static ASSISTANT_USED: AtomicBool = AtomicBool::new(false);

/// Keeps the text of errors and panics out of every report from now on.
pub(crate) fn withhold_error_texts() {
    ASSISTANT_USED.store(true, Ordering::Relaxed);
}

/// Removes the text of errors and panics. Reports made by [`report`] keep theirs, which is written in the code.
fn without_error_texts(mut event: Event<'static>) -> Event<'static> {
    // Only [`report`] groups its reports itself.
    let ours = event.fingerprint.len() == 1 && event.fingerprint[0] != "{{ default }}";
    if !ours {
        event.message = None;
    }
    event.logentry = None;
    event.culprit = None;
    for exception in &mut event.exception.values {
        exception.value = None;
    }
    event
}

/// What has to be done to make reporting match the settings.
#[derive(Debug, PartialEq, Eq)]
enum Change {
    /// Reporting is as it should be.
    Keep,
    /// Reporting is to be turned off.
    Stop,
    /// Reporting is to be started, or started again with another ID.
    Start,
}

/// Compares what is running, if anything, and the ID it reports with, to what the user allows.
fn change_needed(running: Option<&str>, allowed: bool, tracking_id: &str) -> Change {
    match (running, allowed) {
        (None, false) => Change::Keep,
        (Some(_), false) => Change::Stop,
        (Some(running), true) if running == tracking_id => Change::Keep,
        (_, true) => Change::Start,
    }
}

/// Turns reporting on or off, or changes its ID, to match what the user allows. Calling it again with the same
/// settings does nothing.
pub(crate) fn apply(settings: &AnalyticsSettings) {
    let Ok(mut client) = CLIENT.lock() else { return };
    let allowed = settings.enabled && sends_from_this_build();
    match change_needed(client.as_ref().map(|running| running.tracking_id.as_str()), allowed, &settings.tracking_id) {
        Change::Keep => {}
        Change::Stop => {
            // Letting go of the guard sends what is waiting and stops reporting.
            drop(client.take());
        }
        Change::Start => {
            drop(client.take());
            let guard = sentry::init((DSN, options(Scrubber::current(Some(&settings.tracking_id)))));
            *client = Some(Running { _guard: guard, tracking_id: settings.tracking_id.clone() });
            flush_after_panics();
        }
    }
}

/// Makes sure that a crash is sent before the program ends. The connection lives in a static, which is never dropped
/// when the program is brought down by a panic, so waiting for it to be dropped would lose the report.
fn flush_after_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // Taken after Sentry put its own in, so that the report is made first.
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            previous(info);
            flush();
        }));
    });
}

/// The shortest time between two reports with the same label, so that a failure that repeats in a loop is reported once.
const REPORT_INTERVAL: Duration = Duration::from_secs(60);

/// When each label was last reported.
static LAST_REPORTED: Mutex<Option<HashMap<&'static str, Instant>>> = Mutex::new(None);

/// Whether a report with this label may go now, and notes that it did if so.
fn may_report(last: &mut HashMap<&'static str, Instant>, label: &'static str, now: Instant) -> bool {
    match last.get(label) {
        Some(&then) if now.duration_since(then) < REPORT_INTERVAL => false,
        _ => {
            last.insert(label, now);
            true
        }
    }
}

/// Reports something unexpected that went wrong without crashing the program.
///
/// `label` names the place, such as `"scheduler.recovery"`, and is chosen in the code. `category` says what kind of
/// failure it was in a few fixed words, such as the kind of an I/O error. The text of the error itself is never sent,
/// because it can hold what the user typed: SQL, names of connections and reports, and paths. Nothing is sent
/// unless the user turned analytics on, and the same label is sent at most once a minute.
pub(crate) fn report(label: &'static str, category: &str) {
    if CLIENT.lock().map_or(true, |client| client.is_none()) {
        return;
    }
    let Ok(mut last) = LAST_REPORTED.lock() else { return };
    if !may_report(last.get_or_insert_with(HashMap::new), label, Instant::now()) {
        return;
    }
    drop(last);
    sentry::capture_event(Event {
        message: Some(format!("{label}: {category}")),
        level: sentry::Level::Error,
        // One group per place, whatever the category.
        fingerprint: std::borrow::Cow::Owned(vec![std::borrow::Cow::Borrowed(label)]),
        ..Default::default()
    });
}

/// Reports a failure of the file system, with the kind of failure and no more.
pub(crate) fn report_io(label: &'static str, error: &std::io::Error) {
    report(label, &format!("{:?}", error.kind()));
}

/// Sends what is waiting. Called before the program ends in a way that does not drop the connection.
pub(crate) fn flush() {
    if let Some(client) = sentry::Hub::current().client() {
        client.flush(Some(FLUSH_TIMEOUT));
    }
}

/// Whether reporting is running.
#[cfg(test)]
pub(crate) fn is_running() -> bool {
    CLIENT.lock().is_ok_and(|client| client.is_some())
}

/// Development builds do not report unless asked to, so that testing the program does not fill the project with
/// crashes that are being worked on. Tests never report.
pub(crate) fn sends_from_this_build() -> bool {
    !cfg!(test) && (!cfg!(debug_assertions) || std::env::var_os("AKHSIA_SENTRY").is_some_and(|value| value == "1"))
}

/// The settings of the client: the program version, no personal data, and the scrubbing of what is sent.
fn options(scrubber: Scrubber) -> sentry::ClientOptions {
    let scrubber = Arc::new(scrubber);
    sentry::ClientOptions::new()
        .maybe_release(sentry::release_name!())
        .environment(if cfg!(debug_assertions) { "development" } else { "production" })
        // Never the address of the computer or request details.
        .send_default_pii(false)
        // A name of our own, so that the name of the computer is not looked up and sent.
        .server_name("akhsia")
        .shutdown_timeout(FLUSH_TIMEOUT)
        .before_send(move |event| {
            let event = if ASSISTANT_USED.load(Ordering::Relaxed) { without_error_texts(event) } else { event };
            Some(scrubber.event(event))
        })
}

/// Takes what identifies the user out of texts and events.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Scrubber {
    /// The forms the home folder is written in.
    homes: Vec<String>,
    /// The user's name.
    user: Option<String>,
    /// The analytics ID, which is all that a report says about who it is from.
    tracking_id: Option<String>,
}

impl Scrubber {
    /// Scrubs for the user who is running the program, and puts the analytics ID on what is sent.
    fn current(tracking_id: Option<&str>) -> Self {
        let home = directories::BaseDirs::new().map(|dirs| dirs.home_dir().to_string_lossy().into_owned());
        let user = std::env::var("USER").or_else(|_| std::env::var("USERNAME")).ok();
        Self { tracking_id: tracking_id.map(str::to_string), ..Self::new(home.as_deref(), user.as_deref()) }
    }

    /// Scrubs the given home folder and user name. The home folder is also taken out when it is written with the
    /// other kind of slash, as paths in a report from another system or a build can be.
    fn new(home: Option<&str>, user: Option<&str>) -> Self {
        let mut homes = Vec::new();
        if let Some(home) = home.map(|home| home.trim_end_matches(['/', '\\'])).filter(|home| home.len() > 1) {
            for form in [home.to_string(), home.replace('\\', "/"), home.replace('/', "\\")] {
                if !homes.contains(&form) {
                    homes.push(form);
                }
            }
            // The longest first, so that a shorter form cannot leave part of a longer one behind.
            homes.sort_by_key(|form| std::cmp::Reverse(form.len()));
        }
        let user = user.map(str::trim).filter(|user| user.chars().count() >= MIN_USER_NAME_CHARS).map(str::to_string);
        Self { homes, user, tracking_id: None }
    }

    /// A text without the home folder or the user's name.
    fn text(&self, text: &str) -> String {
        let mut scrubbed = text.to_string();
        for home in &self.homes {
            scrubbed = scrubbed.replace(home.as_str(), HOME_PLACEHOLDER);
        }
        if let Some(user) = &self.user {
            scrubbed = scrubbed.replace(user.as_str(), USER_PLACEHOLDER);
        }
        scrubbed
    }

    /// A message without what identifies the user, the names they gave things, paths or secrets, and short.
    fn message(&self, message: &str) -> String {
        // The home folder first, as it may have a space in it, which ends a path for the redaction.
        let scrubbed = crate::redaction::for_sending(&self.text(message));
        if scrubbed.chars().count() > MAX_MESSAGE_CHARS {
            let mut short: String = scrubbed.chars().take(MAX_MESSAGE_CHARS).collect();
            short.push('…');
            short
        } else {
            scrubbed
        }
    }

    fn frame(&self, frame: &mut Frame) {
        // The package of a frame from native code is the library it was in, which is a path.
        for path in [&mut frame.filename, &mut frame.abs_path, &mut frame.package] {
            if let Some(text) = path {
                *text = self.text(text);
            }
        }
        // What the frame's code looked like is source text and variables, which are not sent.
        frame.vars.clear();
        frame.pre_context.clear();
        frame.context_line = None;
        frame.post_context.clear();
    }

    fn stacktrace(&self, stacktrace: &mut Stacktrace) {
        for frame in &mut stacktrace.frames {
            self.frame(frame);
        }
    }

    /// An event as it may leave the machine: no user, no computer name, no home folder or user name in any path or
    /// text, and nothing that was attached by hand.
    fn event(&self, mut event: Event<'static>) -> Event<'static> {
        // Nothing about who the user is, only the random ID that tells one installation from another.
        event.user = self.tracking_id.as_ref().map(|id| User { id: Some(id.clone()), ..Default::default() });
        event.server_name = None;
        event.tags.clear();
        event.request = None;
        event.breadcrumbs = Default::default();
        event.extra.clear();
        if let Some(message) = &mut event.message {
            *message = self.message(message);
        }
        if let Some(entry) = &mut event.logentry {
            entry.message = self.message(&entry.message);
            entry.params.clear();
        }
        for exception in &mut event.exception.values {
            if let Some(value) = &mut exception.value {
                *value = self.message(value);
            }
            if let Some(stacktrace) = &mut exception.stacktrace {
                self.stacktrace(stacktrace);
            }
        }
        for thread in &mut event.threads.values {
            if let Some(name) = &mut thread.name {
                *name = crate::redaction::for_sending(&self.text(name));
            }
            if let Some(stacktrace) = &mut thread.stacktrace {
                self.stacktrace(stacktrace);
            }
        }
        if let Some(stacktrace) = &mut event.stacktrace {
            self.stacktrace(stacktrace);
        }
        // The libraries the program had loaded are listed with where they are on this machine.
        for image in &mut event.debug_meta.to_mut().images {
            if let DebugImage::Symbolic(image) = image {
                image.name = self.text(&image.name);
            }
        }
        event
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sentry::protocol::{Exception, Thread, Values};

    #[test]
    fn nothing_that_was_said_leaves_with_a_report_once_the_assistant_was_on() {
        let panic = Event {
            message: Some("said: secret plan".into()),
            exception: Values { values: vec![Exception { ty: "panic".into(), value: Some("secret plan".into()), ..Default::default() }] },
            ..Default::default()
        };
        let sent = without_error_texts(panic);
        assert!(!format!("{sent:?}").contains("secret plan"));
        assert_eq!(sent.exception.values[0].ty, "panic");
        let ours = Event { message: Some("place: kind".into()), fingerprint: std::borrow::Cow::Owned(vec!["place".into()]), ..Default::default() };
        assert_eq!(without_error_texts(ours).message.as_deref(), Some("place: kind"));
    }

    #[test]
    fn the_home_folder_and_the_users_name_are_taken_out_of_a_text() {
        let scrubber = Scrubber::new(Some("/home/jordan"), Some("jordan"));
        assert_eq!(scrubber.text("/home/jordan/Projects/Akhsia/src/main.rs"), "~/Projects/Akhsia/src/main.rs");
        assert_eq!(scrubber.text("owner jordan wrote it"), "owner <user> wrote it");
        assert_eq!(scrubber.text("nothing to take out"), "nothing to take out");
    }

    #[test]
    fn a_home_folder_is_found_with_either_kind_of_slash() {
        let scrubber = Scrubber::new(Some(r"C:\Users\Jordan Smith"), Some("Jordan Smith"));
        assert_eq!(scrubber.text(r"C:\Users\Jordan Smith\AppData\x.rs"), r"~\AppData\x.rs");
        assert_eq!(scrubber.text("C:/Users/Jordan Smith/AppData/x.rs"), "~/AppData/x.rs");
    }

    #[test]
    fn a_short_user_name_is_left_alone_and_so_is_a_root_home_folder() {
        let scrubber = Scrubber::new(Some("/"), Some("ab"));
        assert_eq!(scrubber, Scrubber::default());
        assert_eq!(scrubber.text("/usr/lib about"), "/usr/lib about");
    }

    #[test]
    fn a_long_message_is_cut_short() {
        let scrubber = Scrubber::default();
        let long = "x".repeat(MAX_MESSAGE_CHARS + 50);
        let short = scrubber.message(&long);
        assert_eq!(short.chars().count(), MAX_MESSAGE_CHARS + 1);
        assert!(short.ends_with('…'));
        assert_eq!(scrubber.message("short"), "short");
    }

    #[test]
    fn an_event_leaves_without_the_user_the_computer_or_the_home_folder() {
        let scrubber = Scrubber::new(Some("/home/jordan"), Some("jordan"));
        let frame = Frame {
            filename: Some("/home/jordan/.cargo/registry/src/x/lib.rs".into()),
            abs_path: Some("/home/jordan/Projects/Akhsia/src/app.rs".into()),
            package: Some("/home/jordan/Projects/Akhsia/target/debug/libx.so".into()),
            context_line: Some("let secret = query;".into()),
            ..Default::default()
        };
        let event = Event {
            user: Some(User { username: Some("jordan".into()), ..Default::default() }),
            server_name: Some("jordans-laptop".into()),
            message: Some("failed in /home/jordan/report.akh".into()),
            tags: [("who".to_string(), "jordan".to_string())].into_iter().collect(),
            threads: Values::from(vec![Thread { name: Some("worker for jordan".into()), ..Default::default() }]),
            exception: Values::from(vec![Exception {
                ty: "panic".into(),
                value: Some("could not open /home/jordan/Documents/sales.akh".into()),
                stacktrace: Some(Stacktrace { frames: vec![frame], ..Default::default() }),
                ..Default::default()
            }]),
            ..Default::default()
        };
        let sent = scrubber.event(event);
        assert!(sent.user.is_none());
        assert!(sent.server_name.is_none());
        assert!(sent.tags.is_empty(), "no tags");
        assert_eq!(sent.threads.values[0].name.as_deref(), Some("worker for <user>"));
        // A path in what a report says is left out whole, not only the home folder in it.
        assert_eq!(sent.message.as_deref(), Some("failed in <path>"));
        let exception = &sent.exception.values[0];
        assert_eq!(exception.value.as_deref(), Some("could not open <path>"));
        let frame = &exception.stacktrace.as_ref().unwrap().frames[0];
        assert_eq!(frame.filename.as_deref(), Some("~/.cargo/registry/src/x/lib.rs"));
        assert_eq!(frame.abs_path.as_deref(), Some("~/Projects/Akhsia/src/app.rs"));
        assert_eq!(frame.package.as_deref(), Some("~/Projects/Akhsia/target/debug/libx.so"), "the library a frame was in");
        assert!(frame.context_line.is_none(), "no lines of source go with it");
    }

    #[test]
    fn a_message_leaves_without_names_paths_or_secrets() {
        crate::redaction::remember_name("Crash Test Payroll");
        crate::redaction::remember("crash-test-secret-value");
        let scrubber = Scrubber::new(Some(r"C:\Users\Jordan Smith"), Some("Jordan Smith"));
        assert_eq!(scrubber.message(r"could not open C:\Users\Jordan Smith\Documents\pay.akh"), "could not open <path>");
        assert_eq!(
            scrubber.message(r"query on Crash Test Payroll failed: D:\Reports\pay.akh, PWD=x1; key crash-test-secret-value"),
            "query on REDACTED_NAME failed: <path>, PWD=REDACTED_PASSWORD; key REDACTED_SECRET"
        );
        assert_eq!(scrubber.message("index out of bounds: the len is 3 but the index is 7"), "index out of bounds: the len is 3 but the index is 7");
    }

    #[test]
    fn a_report_carries_the_analytics_id_and_nothing_else_about_the_user() {
        let mut scrubber = Scrubber::new(Some("/home/jordan"), Some("jordan"));
        scrubber.tracking_id = Some("5b0c9a52-0d5e-4d1e-9a3f-0a7b1c2d3e4f".to_string());
        let event = Event {
            user: Some(User { username: Some("jordan".into()), email: Some("jordan@example.com".into()), ip_address: Some("10.0.0.2".parse().unwrap()), ..Default::default() }),
            ..Default::default()
        };
        let user = scrubber.event(event).user.expect("the ID");
        assert_eq!(user.id.as_deref(), Some("5b0c9a52-0d5e-4d1e-9a3f-0a7b1c2d3e4f"));
        assert!(user.username.is_none() && user.email.is_none() && user.ip_address.is_none());
    }

    #[test]
    fn reporting_is_started_stopped_or_restarted_to_match_what_the_user_allows() {
        assert_eq!(change_needed(None, false, "a"), Change::Keep);
        assert_eq!(change_needed(None, true, "a"), Change::Start);
        assert_eq!(change_needed(Some("a"), true, "a"), Change::Keep);
        assert_eq!(change_needed(Some("a"), true, "b"), Change::Start, "a new ID is a new start");
        assert_eq!(change_needed(Some("a"), false, "a"), Change::Stop);
    }

    #[test]
    fn the_settings_send_no_personal_data_and_name_the_program_version() {
        let options = options(Scrubber::default());
        assert!(!options.send_default_pii);
        assert_eq!(options.server_name.as_deref(), Some("akhsia"));
        assert!(options.release.is_some_and(|release| release.contains(env!("CARGO_PKG_VERSION"))));
        assert!(options.before_send.is_some());
    }

    #[test]
    fn nothing_is_sent_from_a_test_even_when_reporting_is_turned_on() {
        let mut settings = AnalyticsSettings { enabled: true, tracking_id: AnalyticsSettings::new_tracking_id(), ..Default::default() };
        apply(&settings);
        assert!(!is_running());
        settings.enabled = false;
        apply(&settings);
        assert!(!is_running());
    }

    #[test]
    fn the_same_place_is_reported_once_a_minute() {
        let mut last = HashMap::new();
        let t0 = Instant::now();
        assert!(may_report(&mut last, "a", t0));
        assert!(!may_report(&mut last, "a", t0 + Duration::from_secs(30)));
        assert!(may_report(&mut last, "b", t0 + Duration::from_secs(30)));
        assert!(may_report(&mut last, "a", t0 + Duration::from_secs(61)));
    }

    #[test]
    fn nothing_is_reported_while_reporting_is_off() {
        // No client runs in tests; this must be a no-op and must not panic.
        report("test.label", "Category");
        report_io("test.io", &std::io::Error::from(std::io::ErrorKind::NotFound));
        flush();
    }
}
