//! The color picker's memory across sessions: the saved colors, the recent colors and the tab it
//! was last left on. It is shared by every color row in the app, and kept in its own small file
//! beside the preferences.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::model::{ColorEntry, RECENT_CAPACITY, SAVED_CAPACITY, record_color};

/// The tabs of the dialog.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PickerTab {
    Saved,
    Standard,
    Custom,
}

/// What the picker remembers.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub(crate) struct PickerMemory {
    /// Newest first.
    #[serde(default)]
    pub(crate) saved: Vec<ColorEntry>,
    /// Newest first.
    #[serde(default)]
    pub(crate) recent: Vec<ColorEntry>,
    /// The tab used last, if any.
    #[serde(default)]
    pub(crate) last_tab: Option<PickerTab>,
}

impl PickerMemory {
    /// The tab to open on: the last one used, or Standard when none is recorded.
    pub(crate) fn start_tab(&self) -> PickerTab {
        self.last_tab.unwrap_or(PickerTab::Standard)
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

/// The file the memory is kept in, beside the preferences file.
fn memory_path() -> Option<PathBuf> {
    crate::app_settings::preferences_file_path().ok().map(|path| path.with_file_name("color_picker.json"))
}

/// Reads the memory; a missing or unreadable file is an empty memory.
pub(crate) fn load() -> PickerMemory {
    memory_path().map(|path| load_from(&path)).unwrap_or_default()
}

/// Writes the memory. A failure is logged and otherwise ignored: the picker works without it.
pub(crate) fn save(memory: &PickerMemory) {
    let Some(path) = memory_path() else {
        return;
    };
    if let Err(error) = save_to(&path, memory) {
        log::warn!("the color picker's saved colors were not written: {error}");
    }
}

fn load_from(path: &Path) -> PickerMemory {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_to(path: &Path, memory: &PickerMemory) -> Result<(), String> {
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    }
    let text = serde_json::to_string_pretty(memory).map_err(|error| error.to_string())?;
    std::fs::write(path, text).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_tab_is_standard_until_one_is_recorded() {
        let mut memory = PickerMemory::default();
        assert_eq!(memory.start_tab(), PickerTab::Standard);
        memory.last_tab = Some(PickerTab::Custom);
        assert_eq!(memory.start_tab(), PickerTab::Custom);
    }

    #[test]
    fn the_saved_list_holds_three_rows_of_seven_and_the_recent_list_one_row() {
        let mut memory = PickerMemory::default();
        for index in 0..30u32 {
            let color = format!("#{index:06x}ff");
            memory.save_color(&color);
            memory.use_color(&color);
        }
        assert_eq!(memory.saved.len(), 21);
        assert_eq!(memory.recent.len(), 7);
        assert_eq!(memory.saved[0].color, "#00001dff", "the newest is first");
        assert_eq!(memory.saved[20].color, "#000009ff", "the oldest ones were dropped");
    }

    #[test]
    fn the_memory_survives_a_write_and_a_read() {
        let directory = std::env::temp_dir().join(format!("akhsia-color-picker-{}", std::process::id()));
        let path = directory.join("color_picker.json");
        let mut memory = PickerMemory::default();
        memory.save_color("#112233ff");
        memory.last_tab = Some(PickerTab::Saved);
        save_to(&path, &memory).unwrap();
        assert_eq!(load_from(&path), memory);
        let _ = std::fs::remove_dir_all(directory);
        assert_eq!(load_from(&path), PickerMemory::default(), "a missing file is an empty memory");
    }
}
