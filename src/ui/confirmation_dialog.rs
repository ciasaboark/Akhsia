//! Standard text-only confirmation windows shared by warning and deletion prompts.
#![allow(deprecated)] // Standalone windows are intentional; AlertDialog uses adaptive overlays.

use std::cell::Cell;
use adw::prelude::*;
use relm4::gtk::{self, prelude::*};

/// A standard alert and its GTK window, for callers that attach a parent before presentation.
pub(crate) struct ConfirmationDialog {
    /// Standalone modal window.
    pub(crate) window: gtk::Window,
    /// Standard heading, body, optional content, and response controls.
    pub(crate) alert: adw::MessageDialog,
}

/// Builds a confirmation with Cancel as both keyboard default and dismissal response. Each
/// instance resolves once; closing or repeating a response cannot approve an operation twice.
pub(crate) fn build_confirmation(
    parent: Option<&gtk::Window>,
    heading: &str,
    body: &str,
    accept_label: &str,
    destructive: bool,
    on_accept: impl Fn() + 'static,
    on_cancel: impl Fn() + 'static,
) -> ConfirmationDialog {
    let alert = adw::MessageDialog::new(parent, Some(heading), Some(body));
    alert.set_modal(true);
    alert.add_responses(&[("cancel", "Cancel"), ("accept", accept_label)]);
    alert.set_response_appearance("accept", if destructive {
        adw::ResponseAppearance::Destructive
    } else {
        adw::ResponseAppearance::Suggested
    });
    alert.set_default_response(Some("cancel"));
    alert.set_close_response("cancel");
    let resolved = Cell::new(false);
    alert.connect_response(None, move |_, response| {
        if !resolved.replace(true) {
            if response == "accept" { on_accept(); } else { on_cancel(); }
        }
    });
    ConfirmationDialog { window: alert.clone().upcast(), alert }
}

/// Builds an irreversible deletion alert. Names remain literal text, including markup symbols.
pub(crate) fn build_delete_dialog(
    item_kind: &str,
    name: &str,
    on_confirm: impl Fn() + 'static,
) -> ConfirmationDialog {
    build_confirmation(None, &format!("Delete {item_kind} {name}?"),
        "This action cannot be undone.", "Delete", true, on_confirm, || {})
}

/// Finds a real response button so tests exercise the standard alert's dismissal handling.
#[cfg(test)]
pub(crate) fn response_button(window: &gtk::Window, label: &str) -> gtk::Button {
    /// Searches GTK's internal response layout without relying on its private hierarchy.
    fn find(widget: &gtk::Widget, label: &str) -> Option<gtk::Button> {
        if let Some(button) = widget.downcast_ref::<gtk::Button>()
            && button.label().as_deref() == Some(label) { return Some(button.clone()); }
        let mut child = widget.first_child();
        while let Some(current) = child {
            if let Some(button) = find(&current, label) { return Some(button); }
            child = current.next_sibling();
        }
        None
    }
    find(window.upcast_ref(), label).expect("the response button exists")
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use super::*;

    /// Standard confirmations must have no artwork, use safe defaults, and resolve once for
    /// either response or window dismissal. These guarantees apply to every converted prompt.
    #[gtk::test]
    fn standard_confirmations_cancel_safely_and_resolve_once() {
        adw::init().unwrap();
        let parent = gtk::Window::new();
        for action in ["Cancel", "Delete", "window close"] {
            let accepted = Rc::new(Cell::new(0)); let cancelled = Rc::new(Cell::new(0));
            let yes = accepted.clone(); let no = cancelled.clone();
            let dialog = build_confirmation(Some(&parent), "Delete item <A> & B?",
                "This action cannot be undone.", "Delete", true,
                move || yes.set(yes.get()+1), move || no.set(no.get()+1));
            assert_eq!(dialog.alert.heading().as_deref(), Some("Delete item <A> & B?"));
            assert!(!dialog.alert.is_heading_use_markup());
            assert!(dialog.alert.extra_child().is_none());
            assert_eq!(dialog.alert.default_response().as_deref(), Some("cancel"));
            assert_eq!(dialog.alert.close_response(), "cancel");
            assert_eq!(dialog.alert.response_appearance("accept"), adw::ResponseAppearance::Destructive);
            assert_eq!(dialog.window.transient_for().as_ref(), Some(&parent));
            dialog.window.present();
            if action == "window close" { dialog.window.close(); }
            else { response_button(&dialog.window, action).emit_clicked(); }
            assert_eq!(accepted.get(), i32::from(action == "Delete"));
            assert_eq!(cancelled.get(), i32::from(action != "Delete"));
            dialog.alert.response("accept");
            assert_eq!(accepted.get() + cancelled.get(), 1);
            assert!(!dialog.window.is_visible());
        }
    }
}
