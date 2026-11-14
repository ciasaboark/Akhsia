//! Standard alert window for a linked image whose source file cannot be loaded.
#![allow(deprecated)] // MessageDialog preserves standalone windows rather than adaptive overlays.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk::{self, prelude::*};

/// Shows the missing image path and offers cancellation, clearing the image, or choosing a
/// replacement. The existing link stays unchanged unless an action explicitly replaces it.
pub(crate) fn show_broken_link_dialog(
    parent: Option<&gtk::Window>,
    missing_path: &str,
    on_clear: Rc<dyn Fn()>,
    on_pick: Rc<dyn Fn()>,
) {
    build_broken_link_dialog(parent, missing_path, on_clear, on_pick).present();
}

/// Builds the text-only alert with Cancel as its default/close response. Response handling is
/// guarded so closing after a choice cannot apply another action or invoke the picker twice.
fn build_broken_link_dialog(
    parent: Option<&gtk::Window>,
    missing_path: &str,
    on_clear: Rc<dyn Fn()>,
    on_pick: Rc<dyn Fn()>,
) -> adw::MessageDialog {
    let body = format!("The linked image could not be loaded:\n\n{missing_path}");
    let dialog = adw::MessageDialog::new(parent, Some("Image Not Found"), Some(&body));
    dialog.set_modal(true);
    dialog.add_responses(&[
        ("cancel", "Cancel"),
        ("clear", "Clear Image"),
        ("choose", "Choose Image…"),
    ]);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    dialog.set_response_appearance("clear", adw::ResponseAppearance::Destructive);
    let resolved = Cell::new(false);
    dialog.connect_response(None, move |_, response| {
        if !resolved.replace(true) {
            match response {
                "clear" => on_clear(),
                "choose" => on_pick(),
                _ => {}
            }
        }
    });
    dialog
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Click real response buttons to include libadwaita's window dismissal behavior.
    fn button_labeled(widget: &gtk::Widget, label: &str) -> Option<gtk::Button> {
        if let Some(button) = widget.downcast_ref::<gtk::Button>()
            && button.label().as_deref() == Some(label)
        {
            return Some(button.clone());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            if let Some(button) = button_labeled(&current, label) {
                return Some(button);
            }
            child = current.next_sibling();
        }
        None
    }

    /// Paths can contain markup characters and must stay literal. Clearing is destructive;
    /// accidental Enter/Escape must instead preserve the existing image link.
    #[gtk::test]
    fn missing_image_alert_shows_path_and_safe_defaults() {
        adw::init().expect("libadwaita initializes");
        let parent = gtk::Window::new();
        let dialog = build_broken_link_dialog(Some(&parent), "/tmp/<image> & photo.png",
            Rc::new(|| {}), Rc::new(|| {}));
        assert_eq!(dialog.heading().as_deref(), Some("Image Not Found"));
        assert_eq!(dialog.body(), "The linked image could not be loaded:\n\n/tmp/<image> & photo.png");
        assert!(!dialog.is_body_use_markup());
        assert_eq!(dialog.default_response().as_deref(), Some("cancel"));
        assert_eq!(dialog.close_response(), "cancel");
        assert_eq!(dialog.response_appearance("clear"), adw::ResponseAppearance::Destructive);
        assert!(dialog.is_modal());
        assert_eq!(dialog.transient_for().as_ref(), Some(&parent));
    }

    /// Every exit path must invoke only its selected action, once. In particular, cancellation
    /// and window close must neither clear the widget nor launch a file picker.
    #[gtk::test]
    fn missing_image_actions_preserve_cancellation_and_resolve_once() {
        adw::init().expect("libadwaita initializes");
        let parent = gtk::Window::new();
        for action in ["Cancel", "Clear Image", "Choose Image…", "window close"] {
            let cleared = Rc::new(Cell::new(0));
            let chosen = Rc::new(Cell::new(0));
            let clear_count = cleared.clone();
            let choose_count = chosen.clone();
            let dialog = build_broken_link_dialog(Some(&parent), "/tmp/missing.png",
                Rc::new(move || clear_count.set(clear_count.get() + 1)),
                Rc::new(move || choose_count.set(choose_count.get() + 1)));
            dialog.present();
            if action == "window close" {
                dialog.close();
            } else {
                button_labeled(dialog.upcast_ref(), action).expect("response button exists").emit_clicked();
            }
            assert_eq!(cleared.get(), i32::from(action == "Clear Image"));
            assert_eq!(chosen.get(), i32::from(action == "Choose Image…"));
            assert!(!dialog.is_visible());
            // Duplicate responses cannot clear an image or open another picker.
            dialog.response("clear");
            assert_eq!(cleared.get(), i32::from(action == "Clear Image"));
            assert_eq!(chosen.get(), i32::from(action == "Choose Image…"));
        }
    }
}
