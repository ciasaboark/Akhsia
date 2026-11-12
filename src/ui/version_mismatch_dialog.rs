//! The question asked before a report that holds widgets from a newer version is saved:
//! `[ Cancel ]  Version Mismatch  [ Save Anyway ]`, with a short warning below.

use std::cell::Cell;
use std::rc::Rc;

use relm4::gtk::{self, gdk, glib, prelude::*};

/// The warning's lead word, shown in bold.
const WARNING_HEADING: &str = "Warning";
/// What saving does to the report.
const WARNING_TEXT: &str =
    "This report was created with a newer version of the application. Saving this file will revert it to an older version.";
/// What the user risks.
const WARNING_RISK: &str = "Some data might be lost";

/// Builds the window. `on_confirm` runs when the user chooses Save Anyway; `on_decline` runs when
/// the window is left any other way (Cancel or Escape). Exactly one of them runs.
pub(crate) fn build_version_mismatch_dialog(
    parent: Option<&gtk::Window>,
    on_confirm: impl Fn() + 'static,
    on_decline: impl Fn() + 'static,
) -> gtk::Window {
    let window = gtk::Window::new();
    window.set_title(Some("Version Mismatch"));
    window.set_modal(true);
    window.set_transient_for(parent);
    window.set_resizable(false);
    window.set_default_size(460, -1);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(18);
    content.set_margin_bottom(18);
    content.set_margin_start(20);
    content.set_margin_end(20);
    let heading = gtk::Label::new(Some(WARNING_HEADING));
    heading.add_css_class("heading");
    heading.set_xalign(0.0);
    content.append(&heading);
    for text in [WARNING_TEXT, WARNING_RISK] {
        let label = gtk::Label::new(Some(text));
        label.set_wrap(true);
        label.set_xalign(0.0);
        content.append(&label);
    }
    window.set_child(Some(&content));

    // Whether the user chose Save Anyway, so closing the window afterwards is not a decline.
    let confirmed = Rc::new(Cell::new(false));
    let header = gtk::HeaderBar::new();
    crate::ui::dialog_header::add_cancel_closing(&header, &window);
    let save = gtk::Button::with_label("Save Anyway");
    save.add_css_class("destructive-action");
    header.pack_end(&save);
    window.set_titlebar(Some(&header));
    {
        let (window, confirmed) = (window.clone(), confirmed.clone());
        save.connect_clicked(move |_| {
            confirmed.set(true);
            window.close();
        });
    }
    window.connect_close_request(move |_| {
        if confirmed.get() {
            on_confirm();
        } else {
            on_decline();
        }
        glib::Propagation::Proceed
    });

    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let window = window.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                window.close();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }
    window.add_controller(keys);
    window
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(widget: &gtk::Widget, found: &mut Vec<String>) {
        if let Some(label) = widget.downcast_ref::<gtk::Label>() {
            found.push(label.text().to_string());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            labels(&current, found);
            child = current.next_sibling();
        }
    }

    fn button_labeled(widget: &gtk::Widget, text: &str) -> Option<gtk::Button> {
        if let Some(button) = widget.downcast_ref::<gtk::Button>()
            && button.label().as_deref() == Some(text)
        {
            return Some(button.clone());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            if let Some(found) = button_labeled(&current, text) {
                return Some(found);
            }
            child = current.next_sibling();
        }
        None
    }

    fn counts() -> (Rc<Cell<u32>>, Rc<Cell<u32>>) {
        (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)))
    }

    #[gtk::test]
    fn the_window_has_a_titled_header_with_cancel_and_save_anyway_and_a_short_warning() {
        let window = build_version_mismatch_dialog(None, || {}, || {});
        assert_eq!(window.title().as_deref(), Some("Version Mismatch"));
        let titlebar = window.titlebar().expect("a header bar");
        assert!(button_labeled(&titlebar, "Cancel").is_some());
        let save = button_labeled(&titlebar, "Save Anyway").expect("a Save Anyway button");
        assert!(save.has_css_class("destructive-action"));
        let mut text = Vec::new();
        labels(window.child().as_ref().unwrap(), &mut text);
        assert_eq!(text, [WARNING_HEADING, WARNING_TEXT, WARNING_RISK]);
    }

    #[gtk::test]
    fn save_anyway_confirms_and_nothing_else_runs() {
        let (confirmed, declined) = counts();
        let window = build_version_mismatch_dialog(
            None,
            { let confirmed = confirmed.clone(); move || confirmed.set(confirmed.get() + 1) },
            { let declined = declined.clone(); move || declined.set(declined.get() + 1) },
        );
        window.present();
        button_labeled(&window.titlebar().unwrap(), "Save Anyway").unwrap().emit_clicked();
        assert_eq!((confirmed.get(), declined.get()), (1, 0));
    }

    #[gtk::test]
    fn cancel_and_closing_the_window_decline_once() {
        let (confirmed, declined) = counts();
        let make = || {
            build_version_mismatch_dialog(
                None,
                { let confirmed = confirmed.clone(); move || confirmed.set(confirmed.get() + 1) },
                { let declined = declined.clone(); move || declined.set(declined.get() + 1) },
            )
        };
        let window = make();
        window.present();
        button_labeled(&window.titlebar().unwrap(), "Cancel").unwrap().emit_clicked();
        assert_eq!((confirmed.get(), declined.get()), (0, 1));
        let window = make();
        window.present();
        window.close();
        assert_eq!((confirmed.get(), declined.get()), (0, 2));
    }
}
