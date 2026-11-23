//! The card an export shows over its window to say what it is doing, when it takes long enough to be worth it.

use relm4::gtk::{self, prelude::*};

use crate::export::progress::ExportStatus;

/// How long an export has to go on before the card is shown, in milliseconds. A quick one is over before anyone
/// could read it, and a card that flashes is worse than none.
pub(crate) const SHOW_AFTER_MS: u64 = 700;

/// A card, centred over what it is on, with a title and a line or more of what is being done.
#[derive(Clone)]
pub(crate) struct ExportStatusCard {
    card: gtk::Frame,
    lines: gtk::Box,
}

impl ExportStatusCard {
    /// Makes a card that is not shown yet.
    pub(crate) fn new() -> Self {
        Self::with_title("Exporting")
    }

    /// Makes a card with a title of its own that is not shown yet.
    pub(crate) fn with_title(text: &str) -> Self {
        let card = gtk::Frame::new(None);
        card.add_css_class("card");
        // The same look as the other cards over a window's content.
        card.add_css_class("akh-overlay-card");
        card.set_halign(gtk::Align::Center);
        card.set_valign(gtk::Align::Center);
        card.set_visible(false);

        let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
        content.set_width_request(420);
        for set in [
            gtk::Box::set_margin_top as fn(&gtk::Box, i32),
            gtk::Box::set_margin_bottom,
            gtk::Box::set_margin_start,
            gtk::Box::set_margin_end,
        ] {
            set(&content, 20);
        }
        let title_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let title = gtk::Label::new(Some(text));
        title.add_css_class("title-2");
        title.set_xalign(0.0);
        title.set_hexpand(true);
        title_row.append(&title);
        let spinner = gtk::Spinner::new();
        spinner.start();
        title_row.append(&spinner);
        content.append(&title_row);

        let lines = gtk::Box::new(gtk::Orientation::Vertical, 6);
        content.append(&lines);
        card.set_child(Some(&content));
        Self { card, lines }
    }

    /// The card, to put over a window's content.
    pub(crate) fn widget(&self) -> &gtk::Frame {
        &self.card
    }

    /// Replaces what the card says. The first line is the headline and the rest are what is being worked on.
    pub(crate) fn set_status(&self, status: &ExportStatus) {
        while let Some(child) = self.lines.first_child() {
            self.lines.remove(&child);
        }
        for (index, text) in status.lines.iter().enumerate() {
            let label = gtk::Label::new(Some(text));
            label.set_xalign(0.0);
            label.set_wrap(true);
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            if index == 0 {
                label.add_css_class("heading");
            } else {
                label.add_css_class("dim-label");
            }
            self.lines.append(&label);
        }
    }

    /// What the card says, one string for each line.
    #[cfg(test)]
    pub(crate) fn lines(&self) -> Vec<String> {
        std::iter::successors(self.lines.first_child(), |child| child.next_sibling())
            .filter_map(|child| child.downcast::<gtk::Label>().ok())
            .map(|label| label.label().to_string())
            .collect()
    }

    /// Shows the card.
    pub(crate) fn show(&self) {
        self.card.set_visible(true);
    }

    /// Takes the card away and forgets what it said.
    pub(crate) fn hide(&self) {
        self.card.set_visible(false);
        self.set_status(&ExportStatus::default());
    }

    /// Whether the card is shown.
    pub(crate) fn is_shown(&self) -> bool {
        self.card.get_visible()
    }
}
