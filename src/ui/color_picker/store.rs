//! The color picker's memory across sessions: the saved colors, the recent colors, the tab it was
//! last left on and the color space it last showed. It lives in the app's preferences under
//! `colors`, shared by every color row.
//!
//! The preferences belong to the app, so the picker keeps a copy it reads from here, and every
//! change is handed to the function the app installed at startup, which saves it.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use super::model::{RECENT_CAPACITY, SAVED_CAPACITY, record_color};
use crate::app_settings::{ColorPickerTab, ColorSettings};

type Sink = Rc<dyn Fn(ColorSettings)>;

thread_local! {
    /// The colors as last loaded or saved.
    static COLORS: RefCell<ColorSettings> = RefCell::new(ColorSettings::default());
    /// Where a change goes to be saved.
    static SINK: RefCell<Option<Sink>> = const { RefCell::new(None) };
}

/// Gives the picker the saved colors from the preferences, and `sink` to hand changes to.
pub(crate) fn install(colors: ColorSettings, sink: impl Fn(ColorSettings) + 'static) {
    COLORS.with(|current| *current.borrow_mut() = colors);
    SINK.with(|current| *current.borrow_mut() = Some(Rc::new(sink)));
}

/// The colors as they are now.
pub(crate) fn load() -> ColorSettings {
    COLORS.with(|current| current.borrow().clone())
}

/// Keeps the colors, and hands them to the app to be written to the preferences.
pub(crate) fn save(colors: &ColorSettings) {
    COLORS.with(|current| *current.borrow_mut() = colors.clone());
    let sink = SINK.with(|current| current.borrow().clone());
    if let Some(sink) = sink {
        sink(colors.clone());
    }
}

impl ColorSettings {
    /// The tab to open on: the last one used, or Standard when none is recorded.
    pub(crate) fn start_tab(&self) -> ColorPickerTab {
        self.last_tab.unwrap_or(ColorPickerTab::Standard)
    }

    /// Adds a color to the front of the saved colors.
    pub(crate) fn save_color(&mut self, color: &str) {
        record_color(&mut self.saved, color, now_millis(), SAVED_CAPACITY);
    }

    /// Records a color the user selected: it goes to the front of the recent colors.
    pub(crate) fn use_color(&mut self, color: &str) {
        record_color(&mut self.recent, color, now_millis(), RECENT_CAPACITY);
    }
}

fn now_millis() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_tab_is_standard_until_one_is_recorded() {
        let mut colors = ColorSettings::default();
        assert_eq!(colors.start_tab(), ColorPickerTab::Standard);
        colors.last_tab = Some(ColorPickerTab::Custom);
        assert_eq!(colors.start_tab(), ColorPickerTab::Custom);
    }

    #[test]
    fn the_saved_list_holds_three_rows_and_the_recent_list_one_row_of_the_palettes_width() {
        let mut colors = ColorSettings::default();
        for index in 0..40u32 {
            let color = format!("#{index:06x}ff");
            colors.save_color(&color);
            colors.use_color(&color);
        }
        assert_eq!(colors.saved.len(), 30);
        assert_eq!(colors.recent.len(), 10);
        assert_eq!(colors.saved[0].color, "#000027ff", "the newest is first");
        assert_eq!(colors.saved[29].color, "#00000aff", "the oldest ones were dropped");
    }

    #[test]
    fn a_change_is_kept_and_handed_to_the_app() {
        let handed = Rc::new(RefCell::new(Vec::new()));
        let sink = handed.clone();
        install(ColorSettings::default(), move |colors| sink.borrow_mut().push(colors));
        let mut colors = load();
        colors.save_color("#112233ff");
        save(&colors);
        assert_eq!(load(), colors);
        assert_eq!(*handed.borrow(), vec![colors]);
    }
}
