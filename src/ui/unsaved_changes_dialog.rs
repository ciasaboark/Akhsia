//! Standard alert before closing reports with unsaved changes.
#![allow(deprecated)]
use std::cell::Cell;
use adw::prelude::*;
use relm4::gtk::{self, prelude::*};

/// Builds a three-response alert. Cancel is the safe Enter/Escape default; explicit Discard or
/// Save invokes its corresponding callback exactly once, retaining multi-report detail lists.
pub(crate) fn build_unsaved_changes_dialog(
    parent: Option<&gtk::Window>, message: &str, details: Option<&str>,
    discard_label: &str, save_label: &str,
    on_cancel: impl Fn() + 'static, on_discard: impl Fn() + 'static,
    on_save: impl Fn() + 'static,
) -> gtk::Window {
    let body = match details.filter(|value| !value.is_empty()) {
        Some(details) => format!("{message}\n\n{details}"),
        None => message.to_string(),
    };
    let dialog = adw::MessageDialog::new(parent, Some("Save changes before closing?"), Some(&body));
    dialog.set_modal(true);
    dialog.add_responses(&[("cancel", "Cancel"), ("discard", discard_label), ("save", save_label)]);
    dialog.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
    dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    let resolved = Cell::new(false);
    dialog.connect_response(None, move |_, response| {
        if !resolved.replace(true) {
            match response {
                "save" => on_save(),
                "discard" => on_discard(),
                _ => on_cancel(),
            }
        }
    });
    dialog.upcast()
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use super::*;
    use crate::ui::confirmation_dialog::response_button;

    /// All three choices must preserve their distinct save-flow behavior. Window dismissal is
    /// cancellation, and no later response may run a second callback.
    #[gtk::test]
    fn unsaved_alert_resolves_each_choice_once() {
        adw::init().unwrap();
        for action in ["Cancel", "Discard Changes", "Save Changes", "window close"] {
            let counts = Rc::new([Cell::new(0), Cell::new(0), Cell::new(0)]);
            let cancel = counts.clone(); let discard = counts.clone(); let save = counts.clone();
            let window = build_unsaved_changes_dialog(None, "These reports have unsaved changes:",
                Some("• Sales\n• Costs"), "Discard Changes", "Save Changes",
                move || cancel[0].set(cancel[0].get()+1),
                move || discard[1].set(discard[1].get()+1),
                move || save[2].set(save[2].get()+1));
            let alert = window.downcast_ref::<adw::MessageDialog>().unwrap();
            assert!(alert.body().contains("• Sales\n• Costs"));
            assert_eq!(alert.default_response().as_deref(), Some("cancel"));
            assert_eq!(alert.close_response(), "cancel");
            assert_eq!(alert.response_appearance("discard"), adw::ResponseAppearance::Destructive);
            window.present();
            if action == "window close" { window.close(); }
            else { response_button(&window, action).emit_clicked(); }
            assert_eq!(counts[0].get(), i32::from(action=="Cancel" || action=="window close"));
            assert_eq!(counts[1].get(), i32::from(action=="Discard Changes"));
            assert_eq!(counts[2].get(), i32::from(action=="Save Changes"));
            alert.response("save");
            assert_eq!(counts.iter().map(Cell::get).sum::<i32>(), 1);
            assert!(!window.is_visible());
        }
    }
}
