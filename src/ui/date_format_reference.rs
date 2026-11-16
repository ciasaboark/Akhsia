//! The reference window for date and time patterns: the tokens a pattern can use, with examples.

use std::cell::RefCell;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::reference_window::{ReferenceContent, ReferenceRow, ReferenceSection, WindowSlot, show};
use crate::formatting::moment::{LITERAL_TOKEN, TOKEN_DOCS, TokenSection, token_example};

thread_local! {
    /// The open reference window, if there is one.
    static WINDOW: WindowSlot = const { RefCell::new(None) };
}

/// Builds the small button that opens the reference; place it to the right of a pattern entry.
pub(crate) fn reference_button() -> gtk::Button {
    super::reference_window::reference_button("Show the date and time format reference", |button| {
        show_date_format_reference(button)
    })
}

/// Opens the reference window, or brings it to the front when it is already open.
pub(crate) fn show_date_format_reference(anchor: &impl IsA<gtk::Widget>) {
    show(&WINDOW, anchor, content);
}

/// One table for dates, one for times, and one for the combined tokens.
fn content() -> ReferenceContent {
    let section = |section: TokenSection, title: &str| ReferenceSection {
        title: title.to_string(),
        headings: ["Token", "Writes", "Example"],
        rows: TOKEN_DOCS
            .iter()
            .filter(|doc| doc.section == section)
            .map(|doc| {
                let token = if doc.token == LITERAL_TOKEN { "[text]" } else { doc.token };
                ReferenceRow::new(token, doc.meaning, token_example(doc.token))
            })
            .collect(),
    };
    ReferenceContent {
        title: "Date and Time Format Reference",
        intro: "Write a pattern from these tokens, for example YYYY-MM-DD HH:mm Z. Anything else is written \
                as typed; put words in [square brackets] so their letters are not read as tokens. Every \
                example is the moment 2024-03-05 14:07:09.123 at UTC+02:00."
            .to_string(),
        sections: vec![
            section(TokenSection::Date, "Date"),
            section(TokenSection::Time, "Time"),
            section(TokenSection::Combined, "Combined and literal text"),
        ],
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_section_has_rows() {
        let content = super::content();
        assert_eq!(content.sections.len(), 3);
        assert!(content.sections.iter().all(|section| !section.rows.is_empty()));
    }
}
