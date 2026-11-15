//! The font and background color rows shared by the widget detail panels.
//!
//! Both colors may be transparent. The background can also be cleared, which stores no color at
//! all; the font color always has a value. A widget with both shows them together under one
//! "Colors" heading; a widget with one shows its row on its own.

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::ui::blueprint::color_setting_row::AkhColorSettingRow;

/// The font color row: transparency allowed, never empty.
pub(crate) fn font_color_row(hex: &str) -> AkhColorSettingRow {
    AkhColorSettingRow::configured("Font color", true, false, Some(hex))
}

/// The background color row: transparency allowed, and it can be cleared.
pub(crate) fn background_color_row(hex: Option<&str>) -> AkhColorSettingRow {
    AkhColorSettingRow::configured("Background color", true, true, hex)
}

/// Puts color rows under one "Colors" heading.
pub(crate) fn colors_section(rows: &[&AkhColorSettingRow]) -> gtk::Box {
    let section = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let heading = gtk::Label::new(Some("Colors"));
    heading.add_css_class("heading");
    heading.set_xalign(0.0);
    section.append(&heading);
    for row in rows {
        section.append(*row);
    }
    section
}
