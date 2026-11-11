//! The confirmation shown before a widget is deleted from its context menu.

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::icon_dialog::{build_icon_dialog, dialog_text, dialog_title};

/// Asks whether to delete a widget of the given type.
///
/// `on_confirm` runs when Delete Widget is pressed, with whether "Don't ask again" was ticked.
/// Closing the window any other way deletes nothing.
pub(crate) fn show_delete_widget_dialog(
    parent: Option<&gtk::Window>,
    widget_type: &str,
    on_confirm: impl Fn(bool) + 'static,
) {
    // A generic icon until the dialog has its own artwork.
    let dialog = build_icon_dialog(parent, "Delete Widget", "edit-delete-symbolic");

    let dont_ask = gtk::CheckButton::with_label("Don't ask again");
    dont_ask.set_valign(gtk::Align::Center);
    let delete = gtk::Button::with_label("Delete Widget");
    delete.add_css_class("destructive-action");
    dialog.actions.append(&dont_ask);
    dialog.actions.append(&delete);

    dialog.content.append(&dialog_title(&format!("Delete {widget_type} Widget?")));
    dialog.content.append(&dialog_text(
        "The widget is removed from the page. You can undo this from the Edit menu.",
    ));

    {
        let window = dialog.window.clone();
        delete.connect_clicked(move |_| {
            on_confirm(dont_ask.is_active());
            window.close();
        });
    }
    dialog.window.present();
}
