//! The header of a dialog window that has a positive action: `[ Cancel ]  title  [ action ]`.
//!
//! The window's own close button is hidden, so Cancel is the one way out besides Escape. The
//! positive action is packed at the end by the caller.

use relm4::gtk;
use relm4::gtk::prelude::*;

/// Puts a Cancel button at the start of `header` and hides the window's own close button. Cancel
/// runs `on_cancel`, which most windows make a plain `window.close()`.
pub(crate) fn add_cancel_button(header: &gtk::HeaderBar, on_cancel: impl Fn() + 'static) -> gtk::Button {
    header.set_show_title_buttons(false);
    let cancel = gtk::Button::with_label("Cancel");
    header.pack_start(&cancel);
    cancel.connect_clicked(move |_| on_cancel());
    cancel
}

/// Like `add_cancel_button`, for a window that is simply closed to cancel.
pub(crate) fn add_cancel_closing(header: &gtk::HeaderBar, window: &gtk::Window) -> gtk::Button {
    let window = window.clone();
    add_cancel_button(header, move || window.close())
}
