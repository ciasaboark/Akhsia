//! The note that rises from behind the message box when text is copied from the chat, and sinks back after a moment.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

/// How long the note takes to rise, and to sink.
const MOVE: Duration = Duration::from_millis(220);
/// How long it stays once it has risen.
const STAY: Duration = Duration::from_millis(1100);
const MARGIN: i32 = 10;

#[derive(Clone)]
pub(super) struct CopiedNote {
    /// To be laid over the bottom of the conversation. It takes no clicks.
    pub(super) widget: gtk::Revealer,
    text: gtk::Label,
    sinks: Rc<RefCell<Option<glib::SourceId>>>,
}

pub(super) fn words(characters: u64) -> String {
    let digits = characters.to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    format!("Copied {grouped} {} to clipboard", if characters == 1 { "character" } else { "characters" })
}

impl CopiedNote {
    pub(super) fn new() -> Self {
        let text = gtk::Label::builder().css_classes(["ai-copied", "numeric"]).margin_top(MARGIN).margin_start(MARGIN).margin_end(MARGIN).wrap(true).justify(gtk::Justification::Center).build();
        // It slides out of its bottom edge, which is the top of what is below the conversation.
        let widget = gtk::Revealer::builder()
            .child(&text)
            .transition_type(gtk::RevealerTransitionType::SlideUp)
            .transition_duration(u32::try_from(MOVE.as_millis()).unwrap_or(200))
            .halign(gtk::Align::Center)
            .valign(gtk::Align::End)
            .can_target(false)
            .build();
        Self { widget, text, sinks: Rc::default() }
    }

    /// Shows how much was copied, `above` pixels over the bottom. One that is shown already stays for as long again.
    pub(super) fn show(&self, characters: u64, above: i32) {
        let words = words(characters);
        self.text.set_text(&words);
        self.text.set_margin_bottom(MARGIN + above);
        self.widget.set_reveal_child(true);
        // GTK's fallback for screen readers, used where there is none, has no way to announce and would crash.
        if self.widget.at_context().type_().name() != "GtkTestATContext" {
            self.widget.announce(&words, gtk::AccessibleAnnouncementPriority::Medium);
        }
        if let Some(before) = self.sinks.take() {
            before.remove();
        }
        let (widget, sinks) = (self.widget.downgrade(), Rc::downgrade(&self.sinks));
        let due = glib::timeout_add_local_once(MOVE + STAY, move || {
            if let Some(sinks) = sinks.upgrade() {
                sinks.take();
            }
            if let Some(widget) = widget.upgrade() {
                widget.set_reveal_child(false);
            }
        });
        self.sinks.replace(Some(due));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_note_says_how_much_was_copied() {
        assert_eq!(words(1), "Copied 1 character to clipboard");
        assert_eq!(words(0), "Copied 0 characters to clipboard");
        assert_eq!(words(999), "Copied 999 characters to clipboard");
        assert_eq!(words(1_234_567), "Copied 1,234,567 characters to clipboard");
    }
}
