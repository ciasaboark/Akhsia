//! Reporting crashes to the developers, when the user has allowed it.
//!
//! Nothing is sent unless the user turned on "Send crash reports" in the preferences. What is sent is a crash or an
//! unexpected error, the version, the operating system and where in the program it happened. The user's name, the
//! name of the computer and the folders under the user's home are taken out of it first, and no reports, queries,
//! connections or files are ever attached.
//!
//! Builds made for development send nothing, whatever the preference says, unless `AKHSIA_SENTRY=1` is set to try it.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use sentry::protocol::{DebugImage, Event, Frame, Stacktrace};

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

/// Keeps the connection to Sentry open while reporting is on.
static CLIENT: Mutex<Option<sentry::ClientInitGuard>> = Mutex::new(None);

/// Turns reporting on or off to match what the user allows. Calling it again with the same answer does nothing.
pub(crate) fn apply(allowed: bool) {
    let Ok(mut client) = CLIENT.lock() else { return };
    if allowed && client.is_none() && sends_from_this_build() {
        *client = Some(sentry::init((DSN, options(Scrubber::current()))));
    } else if !allowed && let Some(guard) = client.take() {
        // Letting go of the guard sends what is waiting and stops reporting.
        drop(guard);
    }
}

/// Whether reporting is running.
#[cfg(test)]
pub(crate) fn is_running() -> bool {
    CLIENT.lock().is_ok_and(|client| client.is_some())
}

/// Development builds do not report unless asked to, so that testing the program does not fill the project with
/// crashes that are being worked on. Tests never report.
fn sends_from_this_build() -> bool {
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
        .before_send(move |event| Some(scrubber.event(event)))
}

/// Takes what identifies the user out of texts and events.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Scrubber {
    /// The forms the home folder is written in.
    homes: Vec<String>,
    /// The user's name.
    user: Option<String>,
}

impl Scrubber {
    /// Scrubs for the user who is running the program.
    fn current() -> Self {
        let home = directories::BaseDirs::new().map(|dirs| dirs.home_dir().to_string_lossy().into_owned());
        let user = std::env::var("USER").or_else(|_| std::env::var("USERNAME")).ok();
        Self::new(home.as_deref(), user.as_deref())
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
        Self { homes, user }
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

    /// A message without what identifies the user, and short.
    fn message(&self, message: &str) -> String {
        let scrubbed = self.text(message);
        if scrubbed.chars().count() > MAX_MESSAGE_CHARS {
            let mut short: String = scrubbed.chars().take(MAX_MESSAGE_CHARS).collect();
            short.push('…');
            short
        } else {
            scrubbed
        }
    }

    fn frame(&self, frame: &mut Frame) {
        for path in [&mut frame.filename, &mut frame.abs_path] {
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
        event.user = None;
        event.server_name = None;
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
    use sentry::protocol::{Exception, User, Values};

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
            context_line: Some("let secret = query;".into()),
            ..Default::default()
        };
        let event = Event {
            user: Some(User { username: Some("jordan".into()), ..Default::default() }),
            server_name: Some("jordans-laptop".into()),
            message: Some("failed in /home/jordan/report.akh".into()),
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
        assert_eq!(sent.message.as_deref(), Some("failed in ~/report.akh"));
        let exception = &sent.exception.values[0];
        assert_eq!(exception.value.as_deref(), Some("could not open ~/Documents/sales.akh"));
        let frame = &exception.stacktrace.as_ref().unwrap().frames[0];
        assert_eq!(frame.filename.as_deref(), Some("~/.cargo/registry/src/x/lib.rs"));
        assert_eq!(frame.abs_path.as_deref(), Some("~/Projects/Akhsia/src/app.rs"));
        assert!(frame.context_line.is_none(), "no lines of source go with it");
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
        apply(true);
        assert!(!is_running());
        apply(false);
        assert!(!is_running());
    }
}
