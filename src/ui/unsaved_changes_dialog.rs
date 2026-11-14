//! The warning shown before a report with unsaved changes is closed, or before the application
//! exits with some: `[ Cancel ]  Unsaved Changes  [ Discard ] [ Save ]`, with the report's artwork
//! on the left of the message.

use std::cell::Cell;
use std::rc::Rc;

use relm4::gtk::{self, glib, prelude::*};

use crate::ui::icon_dialog::{UNSAVED_REPORT_ARTWORK, build_icon_dialog, dialog_question, dialog_subjects};

/// Builds the window. Exactly one of the three callbacks runs: `on_discard` or `on_save` for the
/// buttons, and `on_cancel` for Cancel, Escape and any other way of leaving the window.
///
/// `details` is a second paragraph under the message, such as the list of reports.
pub(crate) fn build_unsaved_changes_dialog(
    parent: Option<&gtk::Window>,
    message: &str,
    details: Option<&str>,
    discard_label: &str,
    save_label: &str,
    on_cancel: impl Fn() + 'static,
    on_discard: impl Fn() + 'static,
    on_save: impl Fn() + 'static,
) -> gtk::Window {
    let dialog = build_icon_dialog(parent, "Unsaved Changes", UNSAVED_REPORT_ARTWORK);
    if !message.is_empty() {
        dialog.content.append(&dialog_question(message));
    }
    if let Some(details) = details.filter(|details| !details.is_empty()) {
        dialog.content.append(&dialog_subjects(details));
    }

    let discard = gtk::Button::with_label(discard_label);
    discard.add_css_class("destructive-action");
    let save = gtk::Button::with_label(save_label);
    save.add_css_class("suggested-action");
    dialog.actions.append(&discard);
    dialog.actions.append(&save);

    // The window is closed by every button, so what the user chose is remembered first: closing
    // without a choice is a cancel.
    let chosen: Rc<Cell<Choice>> = Rc::new(Cell::new(Choice::None));
    for (button, choice) in [(&discard, Choice::Discard), (&save, Choice::Save)] {
        let (window, chosen) = (dialog.window.clone(), chosen.clone());
        button.connect_clicked(move |_| {
            chosen.set(choice);
            window.close();
        });
    }
    dialog.window.connect_close_request(move |_| {
        match chosen.replace(Choice::Done) {
            Choice::Discard => on_discard(),
            Choice::Save => on_save(),
            Choice::None => on_cancel(),
            // A second close of the same window has already been answered.
            Choice::Done => {}
        }
        glib::Propagation::Proceed
    });
    dialog.window
}

#[derive(Clone, Copy)]
enum Choice {
    None,
    Discard,
    Save,
    Done,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buttons(widget: &gtk::Widget, found: &mut Vec<gtk::Button>) {
        if let Some(button) = widget.downcast_ref::<gtk::Button>() {
            found.push(button.clone());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            buttons(&current, found);
            child = current.next_sibling();
        }
    }

    fn header_button(window: &gtk::Window, label: &str) -> gtk::Button {
        let mut found = Vec::new();
        buttons(&window.titlebar().expect("a header bar"), &mut found);
        found
            .into_iter()
            .find(|button| button.label().as_deref() == Some(label))
            .unwrap_or_else(|| panic!("the header has a {label} button"))
    }

    /// Counts of cancel, discard and save, in that order.
    fn counts() -> (Rc<Cell<u32>>, Rc<Cell<u32>>, Rc<Cell<u32>>) {
        (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)), Rc::new(Cell::new(0)))
    }

    fn build(counts: &(Rc<Cell<u32>>, Rc<Cell<u32>>, Rc<Cell<u32>>)) -> gtk::Window {
        let bump = |cell: &Rc<Cell<u32>>| {
            let cell = cell.clone();
            move || cell.set(cell.get() + 1)
        };
        let window = build_unsaved_changes_dialog(
            None,
            "Report 'Sales' has unsaved changes.",
            Some("• Sales\n• Costs"),
            "Discard Changes",
            "Save Changes",
            bump(&counts.0),
            bump(&counts.1),
            bump(&counts.2),
        );
        window.present();
        window
    }

    #[gtk::test]
    fn the_buttons_are_in_the_header_and_the_message_is_beside_the_artwork() {
        let window = build(&counts());
        assert_eq!(window.title().as_deref(), Some("Unsaved Changes"));
        header_button(&window, "Cancel");
        assert!(header_button(&window, "Discard Changes").has_css_class("destructive-action"));
        assert!(header_button(&window, "Save Changes").has_css_class("suggested-action"));
        // Nothing is left in a bar along the bottom of the body.
        let mut body_buttons = Vec::new();
        buttons(window.child().as_ref().unwrap(), &mut body_buttons);
        assert!(body_buttons.is_empty());
    }

    #[gtk::test]
    fn discard_runs_only_discard() {
        let counts = counts();
        let window = build(&counts);
        header_button(&window, "Discard Changes").emit_clicked();
        assert_eq!((counts.0.get(), counts.1.get(), counts.2.get()), (0, 1, 0));
    }

    #[gtk::test]
    fn save_runs_only_save() {
        let counts = counts();
        let window = build(&counts);
        header_button(&window, "Save Changes").emit_clicked();
        assert_eq!((counts.0.get(), counts.1.get(), counts.2.get()), (0, 0, 1));
    }

    #[gtk::test]
    fn cancel_and_closing_the_window_both_cancel_once() {
        let counts = counts();
        let window = build(&counts);
        header_button(&window, "Cancel").emit_clicked();
        assert_eq!((counts.0.get(), counts.1.get(), counts.2.get()), (1, 0, 0));
        let window = build(&counts);
        window.close();
        assert_eq!((counts.0.get(), counts.1.get(), counts.2.get()), (2, 0, 0));
    }
}
