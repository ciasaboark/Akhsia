//! Standard confirmation before saving widgets created with a newer application version.
//! Uses a standalone message window, with cancellation as the safe default.
#![allow(deprecated)]

use std::cell::Cell;

use adw::prelude::*;
use relm4::gtk::{self, prelude::*};

/// Explains the compatibility risk without implying the entire report is reverted.
const WARNING_TEXT: &str =
    "This report contains widgets created with a newer version of Akhsia. Saving it with this version may discard widget settings that it does not support.";

/// Builds a modal standalone confirmation. Only Save Anyway invokes `on_confirm`; Cancel,
/// Escape and window dismissal invoke `on_decline`. Each instance resolves exactly once.
pub(crate) fn build_version_mismatch_dialog(
    parent: Option<&gtk::Window>,
    on_confirm: impl Fn() + 'static,
    on_decline: impl Fn() + 'static,
) -> gtk::Window {
    let dialog = adw::MessageDialog::new(parent, Some("Save using this version?"), Some(WARNING_TEXT));
    dialog.set_modal(true);
    dialog.add_responses(&[("cancel", "Cancel"), ("save", "Save Anyway")]);
    dialog.set_response_appearance("save", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    let resolved = Cell::new(false);
    dialog.connect_response(None, move |_, response| {
        // Closing after a response must not resolve the pending save a second time.
        if !resolved.replace(true) {
            if response == "save" {
                on_confirm();
            } else {
                on_decline();
            }
        }
    });
    dialog.upcast()
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use super::*;

    /// Find the real response button so tests include libadwaita's dismissal handling.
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

    /// Verify that the warning explains the actual compatibility risk and cannot default to
    /// discarding unsupported settings through an accidental Enter or Escape.
    #[gtk::test]
    fn standard_confirmation_uses_safe_defaults_and_precise_warning() {
        adw::init().expect("libadwaita initializes");
        let parent = gtk::Window::new();
        let window = build_version_mismatch_dialog(Some(&parent), || {}, || {});
        let dialog = window.downcast_ref::<adw::MessageDialog>().unwrap();
        assert_eq!(dialog.heading().as_deref(), Some("Save using this version?"));
        assert_eq!(dialog.body(), WARNING_TEXT);
        assert_eq!(dialog.default_response().as_deref(), Some("cancel"));
        assert_eq!(dialog.close_response(), "cancel");
        assert_eq!(dialog.response_appearance("save"), adw::ResponseAppearance::Destructive);
        assert!(dialog.is_modal());
        assert_eq!(dialog.transient_for().as_ref(), Some(&parent));
        assert!(dialog.extra_child().is_none(), "This is a standard text-only confirmation.");
    }

    /// Confirm, cancel, and window dismissal must choose exactly one save-flow callback.
    /// A duplicate response must never save again or approve a previously cancelled save.
    #[gtk::test]
    fn each_confirmation_path_resolves_once() {
        adw::init().expect("libadwaita initializes");
        let parent = gtk::Window::new();
        for action in ["Save Anyway", "Cancel", "window close"] {
            let confirmed = Rc::new(Cell::new(0));
            let declined = Rc::new(Cell::new(0));
            let yes = confirmed.clone();
            let no = declined.clone();
            let window = build_version_mismatch_dialog(Some(&parent),
                move || yes.set(yes.get() + 1),
                move || no.set(no.get() + 1));
            window.present();
            if action == "window close" {
                window.close();
            } else {
                button_labeled(window.upcast_ref(), action).expect("response button exists").emit_clicked();
            }
            assert_eq!(confirmed.get(), i32::from(action == "Save Anyway"));
            assert_eq!(declined.get(), i32::from(action != "Save Anyway"));
            assert!(!window.is_visible());
            window.downcast_ref::<adw::MessageDialog>().unwrap().response("save");
            assert_eq!(confirmed.get(), i32::from(action == "Save Anyway"));
            assert_eq!(declined.get(), i32::from(action != "Save Anyway"));
        }
    }
}
