//! Knowing that the window is being closed because the user is logging out or the computer is shutting down.
//!
//! Closing the window of Akhsia asks whether to quit when scheduled reports would stop running. That question makes no
//! sense when the whole session is ending: nobody chose to stop the schedules, and a question that waits for an
//! answer can hold up the logout or the shutdown.
//!
//! Where the desktop tells applications that the session is ending, GTK reports it, and [`mark_ending`] records it.
//! Windows does not tell GTK, but it does say, to anyone who asks, that it is shutting down.

use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the session manager has said that the session is ending.
static ENDING: AtomicBool = AtomicBool::new(false);

/// Records that the session is ending, as the session manager has just said.
pub(crate) fn mark_ending() {
    ENDING.store(true, Ordering::SeqCst);
}

/// Whether the user is logging out or the computer is shutting down or restarting.
pub(crate) fn is_ending() -> bool {
    ENDING.load(Ordering::SeqCst) || system_says_ending()
}

/// Asks Windows whether the session is shutting down.
#[cfg(windows)]
fn system_says_ending() -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetSystemMetrics(index: i32) -> i32;
    }
    const SM_SHUTTINGDOWN: i32 = 0x2000;
    // SAFETY: a plain query with a constant argument.
    unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) != 0 }
}

/// Other systems say it through the session manager, which GTK passes on to [`mark_ending`].
#[cfg(not(windows))]
fn system_says_ending() -> bool {
    false
}

/// Whether closing the application is to ask about scheduled reports that would stop running.
///
/// It does when something is scheduled and the user chose to close it, and does not when there is a tray icon that
/// keeps the schedules running or the session is ending anyway. (The exit command of the tray icon does not ask either:
/// it is a choice to stop the schedules, and goes straight to the checks for unsaved reports.)
pub(crate) fn warns_about_schedules(enabled_schedules: bool, tray_running: bool, session_ending: bool) -> bool {
    enabled_schedules && !tray_running && !session_ending
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_session_is_not_ending_until_it_is_said_to_be() {
        // Other tests in the program never mark it, so this is the only place that does.
        assert!(!ENDING.load(Ordering::SeqCst));
        mark_ending();
        assert!(is_ending());
        ENDING.store(false, Ordering::SeqCst);
    }

    #[test]
    fn closing_warns_only_for_enabled_schedules_without_a_tray_icon_in_a_session_that_goes_on() {
        assert!(warns_about_schedules(true, false, false));
        assert!(!warns_about_schedules(false, false, false), "nothing is scheduled");
        assert!(!warns_about_schedules(true, true, false), "the tray icon keeps the schedules running");
        assert!(!warns_about_schedules(true, false, true), "the session is ending");
        assert!(!warns_about_schedules(false, true, true));
    }
}
