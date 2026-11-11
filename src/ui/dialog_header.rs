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

/// Moves a dialog's Cancel and action buttons out of the bar along its bottom and into a header,
/// for windows whose content is a template that has its buttons built in. The buttons keep every
/// handler already connected to them; the empty bar, and the separator above it, are hidden.
pub(crate) fn move_buttons_to_header(window: &gtk::Window, cancel: &gtk::Button, action: &gtk::Button) {
    let bar = cancel.parent();
    for button in [cancel, action] {
        if let Some(parent) = button.parent().and_then(|parent| parent.downcast::<gtk::Box>().ok()) {
            parent.remove(button);
        }
    }
    if let Some(bar) = bar {
        bar.set_visible(false);
        if let Some(separator) = bar.prev_sibling().filter(|sibling| sibling.is::<gtk::Separator>()) {
            separator.set_visible(false);
        }
    }
    let header = gtk::HeaderBar::new();
    header.set_show_title_buttons(false);
    header.pack_start(cancel);
    header.pack_end(action);
    window.set_titlebar(Some(&header));
}

/// Gives a window a header with `cancel` at the start and `action` at the end, for windows built
/// in code whose buttons used to sit in a footer. The window title is the header's title.
pub(crate) fn set_header_buttons(window: &gtk::Window, cancel: &gtk::Button, action: &gtk::Button) {
    let header = gtk::HeaderBar::new();
    header.set_show_title_buttons(false);
    header.pack_start(cancel);
    header.pack_end(action);
    window.set_titlebar(Some(&header));
}

/// Like `add_cancel_button`, for a window that is simply closed to cancel.
pub(crate) fn add_cancel_closing(header: &gtk::HeaderBar, window: &gtk::Window) -> gtk::Button {
    let window = window.clone();
    add_cancel_button(header, move || window.close())
}
