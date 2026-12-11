//! Sample notifications shown at startup, for testing how the stack looks and behaves.
//!
//! They show in debug builds. `AKHSIA_SAMPLE_NOTIFICATIONS=1` shows them in any build and `0` hides them. They are
//! always cards in the main window, whatever service the desktop has, and their actions do nothing.

use std::time::Duration;

use relm4::gtk::{self, glib, prelude::*};

use super::{Notice, NoticeAction, NoticeKind, show_card};

const SAMPLES_VARIABLE: &str = "AKHSIA_SAMPLE_NOTIFICATIONS";
/// How long after the window shows the first sample comes.
const FIRST_DELAY: Duration = Duration::from_millis(1_500);
/// The time between one sample and the next.
const BETWEEN: Duration = Duration::from_millis(900);
/// How often the sample download reports progress, and in how many steps it finishes.
const PROGRESS_STEP: Duration = Duration::from_millis(800);
const PROGRESS_STEPS: u32 = 10;
/// How long to wait before looking again whether the window is on the screen, when it was not.
const RETRY: Duration = Duration::from_secs(2);

fn wanted() -> bool {
    match std::env::var(SAMPLES_VARIABLE).as_deref() {
        Ok("1") => true,
        Ok("0") => false,
        _ => cfg!(debug_assertions),
    }
}

/// Shows the samples one after another, once `window` is on the screen, if they are wanted.
pub(crate) fn show_later(window: &gtk::ApplicationWindow) {
    if !wanted() {
        return;
    }
    log::info!("Showing sample notifications ({SAMPLES_VARIABLE}=0 hides them)");
    show_when_visible(window.clone());
}

fn show_when_visible(window: gtk::ApplicationWindow) {
    if window.is_visible() && window.is_mapped() {
        glib::timeout_add_local_once(FIRST_DELAY, || show_from(0));
    } else {
        // Not on the screen yet, as when the program started in the tray.
        glib::timeout_add_local_once(RETRY, move || show_when_visible(window));
    }
}

/// Shows sample `index`, then the next one after a pause.
fn show_from(index: usize) {
    let samples: [fn(); 6] = [
        checking_for_updates,
        update_available,
        three_choices,
        download_with_progress,
        could_not_verify,
        report_exported,
    ];
    let Some(sample) = samples.get(index) else {
        return;
    };
    sample();
    glib::timeout_add_local_once(BETWEEN, move || show_from(index + 1));
}

fn nothing() {}

/// Transient, closable, no actions.
fn checking_for_updates() {
    show_card(
        Notice::new(NoticeKind::Info, "Checking for updates")
            .body("Looking for a newer version of Akhsia.")
            .transient(Duration::from_secs(8)),
    );
}

/// Permanent, two actions in a row.
fn update_available() {
    show_card(
        Notice::new(NoticeKind::Success, "Akhsia 0.1.2 is available")
            .body("The update downloads in the background and is installed the next time Akhsia starts.")
            .action(NoticeAction::new("Later", nothing))
            .action(NoticeAction::new("Install now", nothing).suggested()),
    );
}

/// Permanent, three actions one under the other, one of which keeps the card open.
fn three_choices() {
    show_card(
        Notice::new(NoticeKind::Warning, "Scheduled report paused")
            .body("What do we do?")
            .action(NoticeAction::new("Option 1", nothing))
            .action(NoticeAction::new("Option 2", nothing))
            .action(NoticeAction::new("Option 3 (keeps this open)", nothing).keeps_open()),
    );
}

/// Replaced in place as it progresses, then finishes as a transient notification.
fn download_with_progress() {
    progress_step(0);
}

fn progress_step(step: u32) {
    const ID: &str = "sample-download";
    if step >= PROGRESS_STEPS {
        show_card(
            Notice::new(NoticeKind::Success, "Update downloaded")
                .id(ID)
                .body("Akhsia 0.1.2 is installed the next time Akhsia starts.")
                .transient(Duration::from_secs(10)),
        );
        return;
    }
    let percent = step * 100 / PROGRESS_STEPS;
    show_card(
        Notice::new(NoticeKind::Info, "Downloading Akhsia 0.1.2")
            .id(ID)
            .body(format!("{percent}% of 128 MB"))
            .not_closable(),
    );
    glib::timeout_add_local_once(PROGRESS_STEP, move || progress_step(step + 1));
}

/// Transient and not closable: it goes only when its time runs out.
fn could_not_verify() {
    show_card(
        Notice::new(NoticeKind::Error, "The update could not be verified")
            .body("The downloaded file does not match its signature, so it was not installed.")
            .not_closable()
            .transient(Duration::from_secs(14)),
    );
}

/// Transient with an action. It waits its turn when four cards are already shown.
fn report_exported() {
    show_card(
        Notice::new(NoticeKind::Success, "Report exported")
            .body("Monthly sales.pdf was saved to Documents.")
            .action(NoticeAction::new("Show in folder", nothing))
            .transient(Duration::from_secs(12)),
    );
}
