//! The font and background color rows shared by the widget detail panels.
//!
//! Both colors may be transparent. The background can also be cleared, which stores no color at
//! all; the font color always has a value. A widget with both shows them together in one "Colors"
//! card; a widget with one shows its row on its own.

use adw::prelude::*;

use super::panel_rows::card_row;
use crate::ui::blueprint::color_setting_row::AkhColorSettingRow;

/// The font color row: transparency allowed, never empty.
pub(crate) fn font_color_row(hex: &str) -> AkhColorSettingRow {
    AkhColorSettingRow::configured("Font color", true, false, Some(hex))
}

/// The background color row: transparency allowed, and it can be cleared.
pub(crate) fn background_color_row(hex: Option<&str>) -> AkhColorSettingRow {
    AkhColorSettingRow::configured("Background color", true, true, hex)
}

/// Puts color rows in one card titled "Colors".
pub(crate) fn colors_section(rows: &[&AkhColorSettingRow]) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder().title("Colors").build();
    for row in rows {
        group.add(&card_row(*row));
    }
    group
}
