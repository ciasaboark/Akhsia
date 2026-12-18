//! The notices an update shows, from the check to the restart, and the countdowns the user can act on.
//!
//! Every package shows the same sequence: "Checking for updates", then either "Update available" (when the user only
//! wants to hear about updates) or the download with its progress, then numbered steps, then a restart. How many steps
//! there are depends on the package, so each call is given the count.

use std::cell::Cell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::Duration;

use relm4::gtk::glib;

use crate::app_settings::UpdateAction;
use crate::ui::notifications::{self, Notice, NoticeAction, NoticeKind, NoticeProgress};

/// The notice shown while a check runs. It is taken down when the check ends.
const CHECK_ID: &str = "update-check";
/// The notice offering a release that was found but not installed.
const AVAILABLE_ID: &str = "update-available";
/// The notice that follows an install, from the download to the restart.
const DOWNLOAD_ID: &str = "update-download";
/// Progress is shown every this many bytes, so the stack is not redrawn for every chunk of a download.
const PROGRESS_STEP: u64 = 1024 * 1024;
/// How long the countdown runs before the restart, unless the user asks for it sooner.
const RESTART_SECONDS: u32 = 10;
/// How long the user has to back out of an installer that is ready to run.
const INSTALL_DELAY_SECONDS: u32 = 10;
/// The changelog page, built from CHANGELOG.md by the documentation site (docs/hooks/changelog.py).
const CHANGELOG_URL: &str = "https://apps.phobotic.io/akhsia/docs/changelog.html";

/// The version being installed, while its install runs. A failure is reported only when this is set, so a check that
/// found nothing to install and then failed is only logged.
static PENDING_INSTALL: Mutex<Option<String>> = Mutex::new(None);
/// Set when the user puts the restart off, which stops the countdown.
static RESTART_DEFERRED: AtomicBool = AtomicBool::new(false);
/// Set once the program has begun to quit for an update, so that a second click or the end of a countdown does not
/// start it again.
static QUITTING: AtomicBool = AtomicBool::new(false);
/// What runs just before the program quits for the restart, such as starting a relauncher.
static BEFORE_RESTART: Mutex<Option<fn()>> = Mutex::new(None);

const COUNTDOWN_WAITING: u8 = 0;
const COUNTDOWN_CANCELLED: u8 = 1;
const COUNTDOWN_INSTALL_NOW: u8 = 2;
static COUNTDOWN: AtomicU8 = AtomicU8::new(COUNTDOWN_WAITING);

fn pending() -> std::sync::MutexGuard<'static, Option<String>> {
    PENDING_INSTALL.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Opens the changelog.
pub(crate) fn open_changelog() {
    if let Err(error) =
        relm4::gtk::gio::AppInfo::launch_default_for_uri(CHANGELOG_URL, None::<&relm4::gtk::gio::AppLaunchContext>)
    {
        log::warn!("Unable to open the changelog: {error}");
    }
}

/// Shows that a check is running. It is taken down by [`end_check`], [`announce_found`] or [`announce_failed`].
pub(crate) fn announce_checking() {
    notifications::show_from_any_thread(|| {
        Notice::new(NoticeKind::Info, "Checking for updates")
            .id(CHECK_ID)
            .not_closable()
            .progress(NoticeProgress::Pulsing)
    });
}

/// Takes down the notice that a check is running. Does nothing if it is gone already.
pub(crate) fn end_check() {
    notifications::dismiss_from_any_thread(CHECK_ID);
}

/// Shows that a newer version was found. With `Notify` it is offered, with a button that installs it. With `Install`
/// its download is shown, and then its progress, until the restart.
pub(crate) fn announce_found(version: &str, action: UpdateAction) {
    end_check();
    let version = version.to_owned();
    match action {
        UpdateAction::Ignore => {}
        UpdateAction::Notify => notifications::show_from_any_thread(move || {
            Notice::new(NoticeKind::Info, "Update available")
                .body(format!("A new version of Akhsia is available. Install version {version} now?"))
                .id(AVAILABLE_ID)
                .action(NoticeAction::new("View changelog", open_changelog).keeps_open())
                .action(NoticeAction::new("Install", || super::install_now(|_| {})).suggested())
        }),
        UpdateAction::Install => {
            *pending() = Some(version.clone());
            notifications::show_from_any_thread(move || {
                Notice::new(NoticeKind::Info, format!("Downloading Akhsia {version}"))
                    .body("Starting the download.")
                    .id(DOWNLOAD_ID)
                    .not_closable()
                    .progress(NoticeProgress::Pulsing)
            });
        }
    }
}

/// The progress callback for a download of `version`: it shows the download's size as it grows. Each chunk the
/// download reads is passed to it, with the total size when the server gives one.
pub(crate) fn announce_progress(version: &str) -> impl Fn(usize, Option<u64>) {
    let version = version.to_owned();
    let received = Cell::new(0u64);
    let reported = Cell::new(0u64);
    move |chunk, total| {
        let now = received.get() + chunk as u64;
        received.set(now);
        let finished = total.is_some_and(|total| now >= total);
        if !finished && now.saturating_sub(reported.get()) < PROGRESS_STEP {
            return;
        }
        reported.set(now);
        let (body, progress) = match total {
            Some(total) if total > 0 => (
                format!("{} of {}", megabytes(now), megabytes(total)),
                NoticeProgress::Fraction(now as f64 / total as f64),
            ),
            _ => (format!("{} downloaded", megabytes(now)), NoticeProgress::Pulsing),
        };
        let version = version.clone();
        notifications::show_from_any_thread(move || {
            Notice::new(NoticeKind::Info, format!("Downloading Akhsia {version}"))
                .body(body)
                .id(DOWNLOAD_ID)
                .not_closable()
                .progress(progress)
        });
    }
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_048_576.0)
}

/// Shows one step of an install that is not the download, as "Step n of `steps`".
pub(crate) fn announce_stage(version: &str, step: usize, steps: usize, text: &'static str) {
    let version = version.to_owned();
    notifications::show_from_any_thread(move || {
        Notice::new(NoticeKind::Info, format!("Installing Akhsia {version}"))
            .body(format!("Step {step} of {steps}: {text}"))
            .id(DOWNLOAD_ID)
            .not_closable()
            .progress(NoticeProgress::Pulsing)
    });
}

/// Takes down the install notice, when an install stops without an error (the user cancelled it).
pub(crate) fn end_install() {
    pending().take();
    notifications::dismiss_from_any_thread(DOWNLOAD_ID);
}

/// Reports a failed check or install. Only an install that was announced shows an error; a check that failed before
/// anything was found is logged alone, so that a missing network does not show a notice at every start.
pub(crate) fn announce_failed(message: &str) {
    end_check();
    let Some(version) = pending().take() else {
        return;
    };
    notifications::dismiss_from_any_thread(DOWNLOAD_ID);
    // The messages are written to fit into a log line, so they start in lower case.
    let mut letters = message.chars();
    let message: String = letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default();
    notifications::show_from_any_thread(move || {
        Notice::new(NoticeKind::Error, format!("Akhsia {version} was not installed"))
            .body(message)
            .transient(Duration::from_secs(20))
    });
}

/// How the restart after an install behaves.
#[derive(Clone, Copy)]
pub(crate) struct Restart {
    /// How many steps the install showed; the restart is the last.
    pub(crate) steps: usize,
    /// Whether the user may put the restart off until the next launch. Only when the new version is already in place.
    pub(crate) can_wait: bool,
    /// Runs just before the program quits, such as starting a relauncher.
    pub(crate) before_quit: Option<fn()>,
}

/// Counts down to the restart that the installed update needs, and the user can restart at once.
pub(crate) fn announce_restart(version: &str, restart: Restart) {
    pending().take();
    RESTART_DEFERRED.store(false, Ordering::SeqCst);
    *BEFORE_RESTART.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = restart.before_quit;
    let version = version.to_owned();
    glib::MainContext::default().invoke(move || countdown_restart(version, restart, RESTART_SECONDS));
}

fn countdown_restart(version: String, restart: Restart, remaining: u32) {
    if RESTART_DEFERRED.load(Ordering::SeqCst) {
        return;
    }
    if remaining == 0 {
        restart_now();
        return;
    }
    let shown = version.clone();
    let steps = restart.steps;
    notifications::show_from_any_thread(move || {
        let notice = Notice::new(NoticeKind::Success, format!("Akhsia {shown} is installed"))
            .body(format!("Step {steps} of {steps}: restarting in {}.", seconds(remaining)))
            .id(DOWNLOAD_ID);
        let notice = if restart.can_wait {
            notice.action(NoticeAction::new("Later", || {
                RESTART_DEFERRED.store(true, Ordering::SeqCst);
                log::info!("The restart into the new version was put off until the next launch");
            }))
        } else {
            notice
        };
        notice.action(NoticeAction::new("Restart now", restart_now).suggested())
    });
    glib::timeout_add_seconds_local_once(1, move || countdown_restart(version, restart, remaining - 1));
}

fn restart_now() {
    let before = *BEFORE_RESTART.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    quit_for_update(before);
}

/// Ends this copy through GTK, so that its session bus connection is closed cleanly, after running `before_quit`. If
/// GTK has not finished quitting after a few seconds, the process ends anyway, so whatever waits for it is never left
/// waiting. Runs once; later calls do nothing. Call it on the main thread.
pub(crate) fn quit_for_update(before_quit: Option<fn()>) {
    if QUITTING.swap(true, Ordering::SeqCst) {
        return;
    }
    if let Some(before_quit) = before_quit {
        before_quit();
    }
    relm4::gtk::prelude::ApplicationExt::quit(&relm4::main_application());
    glib::timeout_add_seconds_local_once(5, || std::process::exit(0));
}

/// Shows the countdown before an installer runs, and waits for it on the calling (update) thread. Returns true when the
/// installer should run: when the countdown ends, or when the user chooses "Install now". Returns false when the user
/// chooses "Cancel".
pub(crate) fn wait_before_install(version: &str) -> bool {
    COUNTDOWN.store(COUNTDOWN_WAITING, Ordering::SeqCst);
    let shown = version.to_owned();
    glib::MainContext::default().invoke(move || countdown_install(shown, INSTALL_DELAY_SECONDS));
    let deadline = std::time::Instant::now() + Duration::from_secs(u64::from(INSTALL_DELAY_SECONDS));
    loop {
        match COUNTDOWN.load(Ordering::SeqCst) {
            COUNTDOWN_CANCELLED => return false,
            COUNTDOWN_INSTALL_NOW => return true,
            _ => {}
        }
        if std::time::Instant::now() >= deadline {
            return true;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn countdown_install(version: String, remaining: u32) {
    if remaining == 0 || COUNTDOWN.load(Ordering::SeqCst) != COUNTDOWN_WAITING {
        return;
    }
    let shown = version.clone();
    notifications::show_from_any_thread(move || {
        Notice::new(NoticeKind::Info, format!("Installing Akhsia {shown} in {}", seconds(remaining)))
            .body("The download is verified. Cancel to keep the current version.")
            .id(DOWNLOAD_ID)
            .action(NoticeAction::new("Cancel", || COUNTDOWN.store(COUNTDOWN_CANCELLED, Ordering::SeqCst)).keeps_open())
            .action(NoticeAction::new("Install now", || COUNTDOWN.store(COUNTDOWN_INSTALL_NOW, Ordering::SeqCst)).suggested())
    });
    glib::timeout_add_seconds_local_once(1, move || countdown_install(version, remaining - 1));
}

/// "1 second", "2 seconds".
fn seconds(count: u32) -> String {
    if count == 1 { "1 second".to_owned() } else { format!("{count} seconds") }
}
