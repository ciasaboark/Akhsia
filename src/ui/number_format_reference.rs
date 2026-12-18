//! The reference window for number templates: what each character does, and the currencies.
//!
//! Every example is formatted by the same code that formats the data, so the window cannot
//! disagree with what a template really does.

use std::cell::RefCell;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::reference_window::{ReferenceContent, ReferenceRow, ReferenceSection, WindowSlot, show};
use crate::formatting::currency::CURRENCIES;
use crate::formatting::{DataKind, FormatSettings, NumberFormat, NumberMode};

thread_local! {
    /// The open reference window, if there is one.
    static WINDOW: WindowSlot = const { RefCell::new(None) };
}

/// Builds the small button that opens the reference; place it to the right of a template entry.
pub(crate) fn reference_button() -> gtk::Button {
    super::reference_window::reference_button("Show the number format reference", |button| {
        show_number_format_reference(button)
    })
}

/// Opens the reference window, or brings it to the front when it is already open.
pub(crate) fn show_number_format_reference(anchor: &impl IsA<gtk::Widget>) {
    show(&WINDOW, anchor, content);
}

/// Formats `value` with a number format, the way a column would show it.
fn shown(format: NumberFormat, value: &str) -> String {
    let settings = FormatSettings { numbers: format, ..FormatSettings::default() };
    super::format_preferences::sample_text(DataKind::Number, &settings, value)
}

/// A row whose example is `value` shown with a template in Number mode.
fn template_row(template: &str, meaning: &str, value: &str) -> ReferenceRow {
    let format = NumberFormat { mode: NumberMode::Number, template: template.to_string(), ..NumberFormat::default() };
    ReferenceRow::new(template, meaning, format!("{value} → {}", shown(format, value)))
}

fn content() -> ReferenceContent {
    let templates = ReferenceSection {
        title: "Templates".to_string(),
        headings: ["Template", "What it does", "Example"],
        rows: vec![
            template_row("00.00", "0 is a required digit: the integer part is padded and each 0 after the point is an exact decimal", "3.01"),
            template_row("0.0#", "# is an optional digit; it is dropped when it would be a trailing zero", "2"),
            template_row("#,##0.00", "The separators you type are the ones used; the last of . and , is the decimal point", "-1234.5"),
            template_row("#.##0,00", "Swap them for the other convention", "1234.5"),
            template_row("#'##0.00", "A space or an apostrophe between digits groups them", "1234.5"),
            template_row("0.00;(0.00)", "A second section after ; formats negative values", "-4.5"),
            template_row("0.0 kg", "Any other text is written as typed", "3"),
            template_row("\\#0", "A backslash makes the next character literal", "5"),
        ],
    };
    let percent = ReferenceSection {
        title: "Percentages".to_string(),
        headings: ["Template", "What it does", "Example"],
        rows: ["0%", "0.0%"]
            .into_iter()
            .map(|template| {
                let format = NumberFormat { mode: NumberMode::Percentage, template: template.to_string(), ..NumberFormat::default() };
                ReferenceRow::new(
                    template,
                    "In Percentage mode the value is multiplied by 100; the template carries its own percent sign",
                    format!("0.256 → {}", shown(format, "0.256")),
                )
            })
            .collect(),
    };
    let currencies = ReferenceSection {
        title: "Currencies".to_string(),
        headings: ["Code", "Currency", "Example"],
        rows: CURRENCIES
            .iter()
            .map(|currency| {
                let format = NumberFormat {
                    mode: NumberMode::Currency,
                    template: currency.template.to_string(),
                    currency: currency.code.to_string(),
                    ..NumberFormat::default()
                };
                ReferenceRow::new(
                    currency.code,
                    format!("{} (template {})", currency.name, currency.template),
                    format!("-1234.5 → {}", shown(format, "-1234.5")),
                )
            })
            .collect(),
    };
    ReferenceContent {
        title: "Number Format Reference",
        intro: "A template is the shape of the number. Choose Number, Currency or Percentage as the format, \
                then edit its template. Digits are never cut off: a value wider than the template is shown \
                in full."
            .to_string(),
        sections: vec![templates, percent, currencies],
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_examples_are_what_the_formatter_writes() {
        let content = super::content();
        let examples: Vec<&str> = content.sections[0].rows.iter().map(|row| row.example.as_str()).collect();
        assert_eq!(
            examples,
            [
                "3.01 → 03.01",
                "2 → 2.0",
                "-1234.5 → -1,234.50",
                "1234.5 → 1.234,50",
                "1234.5 → 1'234.50",
                "-4.5 → (4.50)",
                "3 → 3.0 kg",
                "5 → #5",
            ]
        );
        assert_eq!(content.sections[1].rows[0].example, "0.256 → 26%");
        assert_eq!(content.sections[1].rows[1].example, "0.256 → 25.6%");
        assert!(content.sections[2].rows.iter().all(|row| !row.example.ends_with("→ ")));
    }
}
