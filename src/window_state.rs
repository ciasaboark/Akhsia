//! Remembering the size and the maximized state of the main window, and putting them back at the next start.
//!
//! The program cannot choose which monitor a window opens on, or where on it: that is up to the window manager. So the
//! size that is restored is one that fits the smallest monitor, whichever the window ends up on.

use std::cell::Cell;

use relm4::gtk::{self, prelude::*};

use crate::app_settings::MainWindowSettings;

/// The size of the window when nothing was saved, or when the saved size cannot be used.
pub(crate) const DEFAULT_SIZE: (i32, i32) = (1400, 900);
/// A saved window smaller than this was not a real window, and is not restored.
const MIN_SIZE: (i32, i32) = (640, 480);
/// A saved window larger than this was not a real window either.
const MAX_SIZE: (i32, i32) = (20_000, 20_000);

/// How the window starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Start {
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) maximized: bool,
}

/// Works out how the window starts, from what was saved and the sizes of the monitors, in logical pixels.
///
/// - Nothing usable saved: the default size.
/// - The smallest monitor is smaller than the default size: the default size, as the window manager is left to deal
///   with a window that cannot fit.
/// - Otherwise the saved size, cut down so that it is no larger than the smallest monitor.
///
/// The window is maximized again if it was maximized, and its size is then the one it returns to when it is not.
pub(crate) fn start_for(saved: &MainWindowSettings, monitors: &[(i32, i32)]) -> Start {
    let usable = saved.width >= MIN_SIZE.0 && saved.height >= MIN_SIZE.1 && saved.width <= MAX_SIZE.0 && saved.height <= MAX_SIZE.1;
    let smallest = monitors.iter().copied().filter(|(width, height)| *width > 0 && *height > 0).min_by_key(|(width, height)| i64::from(*width) * i64::from(*height));
    let (width, height) = match smallest {
        _ if !usable => DEFAULT_SIZE,
        None => (saved.width, saved.height),
        Some((width, height)) if width < DEFAULT_SIZE.0 || height < DEFAULT_SIZE.1 => DEFAULT_SIZE,
        Some((width, height)) => (saved.width.min(width), saved.height.min(height)),
    };
    Start { width, height, maximized: saved.maximized }
}

/// The sizes of the monitors that are connected, in logical pixels.
fn monitor_sizes() -> Vec<(i32, i32)> {
    let Some(display) = gtk::gdk::Display::default() else { return Vec::new() };
    let monitors = display.monitors();
    (0..monitors.n_items())
        .filter_map(|index| monitors.item(index).and_downcast::<gtk::gdk::Monitor>())
        .map(|monitor| {
            let geometry = monitor.geometry();
            (geometry.width(), geometry.height())
        })
        .collect()
}

/// Puts the window as it was left, as far as it fits. Call before the window is shown.
pub(crate) fn restore(window: &gtk::ApplicationWindow, saved: &MainWindowSettings) {
    let start = start_for(saved, &monitor_sizes());
    window.set_default_size(start.width, start.height);
    if start.maximized {
        window.maximize();
    }
}

/// Follows the window, to tell what to save: its size while it is not maximized, and whether it is maximized.
pub(crate) struct Tracker {
    /// The size of the window the last time it was neither maximized nor full screen.
    windowed: Cell<(i32, i32)>,
    /// What was last handed out to be saved.
    saved: Cell<MainWindowSettings>,
    /// Width the window has only while something beside its contents is open, which is not saved.
    extra_width: std::rc::Rc<Cell<i32>>,
}

impl Tracker {
    /// Starts from what was saved, so that nothing is saved until something changes.
    pub(crate) fn new(saved: MainWindowSettings) -> Self {
        Self { windowed: Cell::new((saved.width, saved.height)), saved: Cell::new(saved), extra_width: Default::default() }
    }

    /// Where whatever widens the window for a while says by how much.
    pub(crate) fn extra_width(&self) -> std::rc::Rc<Cell<i32>> {
        self.extra_width.clone()
    }

    /// Looks at the window. Returns what is to be saved if it differs from what was saved before.
    pub(crate) fn sample(&self, window: &gtk::ApplicationWindow) -> Option<MainWindowSettings> {
        if !window.is_visible() {
            return None;
        }
        let maximized = window.is_maximized();
        if !maximized && !window.is_fullscreen() {
            let (width, height) = (window.width() - self.extra_width.get(), window.height());
            if width > 0 && height > 0 {
                self.windowed.set((width, height));
            }
        }
        let (width, height) = self.windowed.get();
        self.changed(MainWindowSettings { width, height, maximized })
    }

    /// Notes `now`, and returns it if it is not what was last noted.
    fn changed(&self, now: MainWindowSettings) -> Option<MainWindowSettings> {
        (self.saved.get() != now).then(|| {
            self.saved.set(now);
            now
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(width: i32, height: i32, maximized: bool) -> MainWindowSettings {
        MainWindowSettings { width, height, maximized }
    }

    #[test]
    fn nothing_saved_starts_at_the_default_size() {
        assert_eq!(start_for(&MainWindowSettings::default(), &[(1920, 1080)]), Start { width: 1400, height: 900, maximized: false });
    }

    #[test]
    fn a_saved_size_that_fits_is_restored() {
        assert_eq!(start_for(&saved(1500, 950, false), &[(2560, 1440)]), Start { width: 1500, height: 950, maximized: false });
    }

    #[test]
    fn the_window_is_never_larger_than_the_smallest_monitor() {
        let monitors = [(3840, 2160), (1920, 1080), (2560, 1440)];
        assert_eq!(start_for(&saved(2400, 1300, false), &monitors), Start { width: 1920, height: 1080, maximized: false });
        // Each side is cut on its own.
        assert_eq!(start_for(&saved(1800, 1300, false), &monitors), Start { width: 1800, height: 1080, maximized: false });
    }

    #[test]
    fn a_monitor_smaller_than_the_default_size_gets_the_default_size() {
        assert_eq!(start_for(&saved(1200, 700, false), &[(1366, 768), (2560, 1440)]), Start { width: 1400, height: 900, maximized: false });
        assert_eq!(start_for(&saved(1500, 950, false), &[(1920, 800)]), Start { width: 1400, height: 900, maximized: false });
    }

    #[test]
    fn sizes_that_cannot_be_real_are_not_restored() {
        for bad in [saved(0, 0, false), saved(-5, 900, false), saved(100, 100, false), saved(639, 900, false), saved(50_000, 900, false)] {
            assert_eq!(start_for(&bad, &[(1920, 1080)]), Start { width: 1400, height: 900, maximized: false }, "{bad:?}");
        }
    }

    #[test]
    fn a_window_that_was_maximized_is_maximized_again_whatever_its_other_size() {
        assert_eq!(start_for(&saved(1500, 950, true), &[(1920, 1080)]), Start { width: 1500, height: 950, maximized: true });
        assert_eq!(start_for(&saved(0, 0, true), &[(1920, 1080)]), Start { width: 1400, height: 900, maximized: true });
    }

    #[test]
    fn with_no_monitors_known_the_saved_size_is_used() {
        assert_eq!(start_for(&saved(1500, 950, false), &[]), Start { width: 1500, height: 950, maximized: false });
        assert_eq!(start_for(&saved(1500, 950, false), &[(0, 0)]), Start { width: 1500, height: 950, maximized: false });
    }

    #[test]
    fn only_a_change_is_handed_out_to_be_saved() {
        let tracker = Tracker::new(saved(1400, 900, false));
        assert_eq!(tracker.changed(saved(1400, 900, false)), None);
        assert_eq!(tracker.changed(saved(1400, 900, true)), Some(saved(1400, 900, true)));
        assert_eq!(tracker.changed(saved(1400, 900, true)), None);
        assert_eq!(tracker.changed(saved(1300, 800, false)), Some(saved(1300, 800, false)));
    }
}
