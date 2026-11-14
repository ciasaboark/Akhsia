//! The confirmation shown before a widget is deleted from its context menu.

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::ui::confirmation_dialog::{ConfirmationDialog, build_confirmation};
use adw::prelude::*;

/// Asks whether to delete a widget of the given type.
///
/// `on_confirm` runs when Delete Widget is pressed, with whether "Don't ask again" was ticked.
/// Closing the window any other way deletes nothing.
pub(crate) fn show_delete_widget_dialog(
    parent: Option<&gtk::Window>,
    widget_type: &str,
    on_confirm: impl Fn(bool) + 'static,
) {
    build_delete_widget_dialog(parent, widget_type, on_confirm).window.present();
}

/// Builds the alert with its existing suppression checkbox as standard extra content.
fn build_delete_widget_dialog(
    parent: Option<&gtk::Window>,
    widget_type: &str,
    on_confirm: impl Fn(bool) + 'static,
) -> ConfirmationDialog {
    let dont_ask = gtk::CheckButton::with_label("Don't ask again");
    let dont_ask_for_confirm = dont_ask.clone();
    let dialog = build_confirmation(parent, &format!("Delete {widget_type} Widget?"),
        "The widget is removed from the page. You can undo this from the Edit menu.",
        "Delete Widget", true, move || on_confirm(dont_ask_for_confirm.is_active()), || {});
    dialog.alert.set_extra_child(Some(&dont_ask));
    dialog
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};
    use super::*;
    use crate::ui::confirmation_dialog::response_button;

    /// The suppression option is meaningful only after confirming deletion. Cancel must not
    /// apply it, and the checkbox value must reach the existing delete callback unchanged.
    #[gtk::test]
    #[allow(deprecated)]
    fn delete_widget_alert_preserves_suppression_choice() {
        adw::init().unwrap();
        for (confirm, suppress) in [(false, true), (true, false), (true, true)] {
            let result = Rc::new(Cell::new(None)); let outcome = result.clone();
            let dialog = build_delete_widget_dialog(None, "Image", move |value| outcome.set(Some(value)));
            let checkbox = dialog.alert.extra_child().unwrap().downcast::<gtk::CheckButton>().unwrap();
            checkbox.set_active(suppress);
            assert_eq!(dialog.alert.response_appearance("accept"), adw::ResponseAppearance::Destructive);
            dialog.window.present();
            response_button(&dialog.window, if confirm {"Delete Widget"} else {"Cancel"}).emit_clicked();
            assert_eq!(result.get(), if confirm {Some(suppress)} else {None});
        }
    }
}
