//! The reference window for duration templates: the tokens, and what whole templates write.
//!
//! Every example is formatted by the same code that formats the data.

use std::cell::RefCell;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::reference_window::{ReferenceContent, ReferenceRow, ReferenceSection, WindowSlot, show};
use crate::formatting::{DataKind, DurationFormat, DurationMode, FormatSettings};

thread_local! {
    /// The open reference window, if there is one.
    static WINDOW: WindowSlot = const { RefCell::new(None) };
}

/// Builds the small button that opens the reference; place it to the right of a template entry.
pub(crate) fn reference_button() -> gtk::Button {
    super::reference_window::reference_button("Show the duration format reference", |button| {
        show_duration_format_reference(button)
    })
}

/// Opens the reference window, or brings it to the front when it is already open.
pub(crate) fn show_duration_format_reference(anchor: &impl IsA<gtk::Widget>) {
    show(&WINDOW, anchor, content);
}

/// `value` shown with `template`, the way a column would show it.
fn shown(template: &str, value: &str) -> String {
    let format = DurationFormat { mode: DurationMode::Custom, template: template.to_string(), ..DurationFormat::default() };
    let settings = FormatSettings { durations: format, ..FormatSettings::default() };
    super::format_preferences::sample_text(DataKind::Duration, &settings, value)
}

/// A row for a whole template, whose example is `value` shown with it.
fn row(template: &str, meaning: &str, value: &str) -> ReferenceRow {
    ReferenceRow::new(template, meaning, format!("{value} → {}", shown(template, value)))
}

/// A row for one token. It is shown inside a small template (written in the example), because a
/// token on its own would take every larger unit with it.
fn token_row(token: &str, meaning: &str, template: &str, value: &str) -> ReferenceRow {
    ReferenceRow::new(token, meaning, format!("{template}: {value} → {}", shown(template, value)))
}

fn content() -> ReferenceContent {
    let tokens = ReferenceSection {
        title: "Tokens".to_string(),
        headings: ["Token", "Writes", "Example"],
        rows: vec![
            token_row("d", "Whole days; hours and smaller units then count the rest of the day", "d[d] h[h]", "36:05:07"),
            token_row("h", "Hours, with as many digits as needed", "h:mm", "04:05:07"),
            token_row("hh", "Hours, at least two digits", "hh:mm", "04:05:07"),
            token_row("m", "Minutes, with as many digits as needed", "h:m", "04:05:07"),
            token_row("mm", "Minutes, two digits", "h:mm", "04:05:07"),
            token_row("s", "Seconds, with as many digits as needed", "m:s", "04:05:07"),
            token_row("ss", "Seconds, two digits", "m:ss", "04:05:07"),
            token_row("SSS", "Milliseconds, three digits", "s.SSS", "00:00:07.123"),
            token_row("[text]", "Text in brackets is written as typed", "h[h] m[m]", "04:05:07"),
        ],
    };
    let templates = ReferenceSection {
        title: "Templates".to_string(),
        headings: ["Template", "What it does", "Example"],
        rows: vec![
            row("h:mm:ss", "Hours, then minutes and seconds in two digits", "04:05:07"),
            row("hh:mm:ss", "The same with the hours in two digits", "04:05:07"),
            row("h:mm:ss", "The largest unit shown takes the overflow, so 36 hours stays 36", "36:05:07"),
            row("d[d] h[h] m[m]", "Days, hours and minutes with letters in [brackets]", "36:05:07"),
            row("m[ min]", "Only minutes: the hours become minutes", "01:30:00"),
            row("s.SSS", "Seconds and milliseconds", "00:00:07.123"),
        ],
    };
    ReferenceContent {
        title: "Duration Format Reference",
        intro: "Write a template from these tokens, for example hh:mm:ss. The largest unit you use takes \
                everything above it, so a template with no d shows 36 hours as 36. Anything else is written \
                as typed; put words in [square brackets]. A plain number in the column counts the unit you \
                choose under \u{201c}A plain number counts\u{201d}."
            .to_string(),
        sections: vec![tokens, templates],
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_examples_are_what_the_formatter_writes() {
        let content = super::content();
        let tokens: Vec<&str> = content.sections[0].rows.iter().map(|row| row.example.as_str()).collect();
        assert_eq!(
            tokens,
            [
                "d[d] h[h]: 36:05:07 → 1d 12h",
                "h:mm: 04:05:07 → 4:05",
                "hh:mm: 04:05:07 → 04:05",
                "h:m: 04:05:07 → 4:5",
                "h:mm: 04:05:07 → 4:05",
                "m:s: 04:05:07 → 245:7",
                "m:ss: 04:05:07 → 245:07",
                "s.SSS: 00:00:07.123 → 7.123",
                "h[h] m[m]: 04:05:07 → 4h 5m",
            ]
        );
        let templates: Vec<&str> = content.sections[1].rows.iter().map(|row| row.example.as_str()).collect();
        assert_eq!(
            templates,
            [
                "04:05:07 → 4:05:07",
                "04:05:07 → 04:05:07",
                "36:05:07 → 36:05:07",
                "36:05:07 → 1d 12h 5m",
                "01:30:00 → 90 min",
                "00:00:07.123 → 7.123",
            ]
        );
    }
}
