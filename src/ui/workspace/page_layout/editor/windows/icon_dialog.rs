//! The shape shared by the editor's small dialogs: a header bar with the actions in it, and a body
//! with an icon on the left, a vertical divider, and the content on the right.
//!
//! It follows the overlay cards for no data and a failed refresh, and the export dialog's header
//! bar, which has its action controls at the right end of the title bar.

use relm4::gtk;
use relm4::gtk::prelude::*;

/// The parts of a dialog built by `build_icon_dialog`, for the caller to fill in.
pub(crate) struct IconDialog {
    /// The window itself.
    pub(crate) window: gtk::Window,
    /// The right end of the header bar, where the action controls go.
    pub(crate) actions: gtk::Box,
    /// The area to the right of the divider.
    pub(crate) content: gtk::Box,
}

/// Builds a modal dialog with the given title and icon, over `parent`.
///
/// The icon is a themed icon name used until each dialog has its own artwork.
pub(crate) fn build_icon_dialog(parent: Option<&gtk::Window>, title: &str, icon_name: &str) -> IconDialog {
    let window = gtk::Window::new();
    window.set_title(Some(title));
    window.set_modal(true);
    window.set_transient_for(parent);
    window.set_resizable(false);
    window.set_default_width(560);

    let header = gtk::HeaderBar::new();
    header.set_show_title_buttons(true);
    // Only the close button, at the left, like the export dialog.
    header.set_decoration_layout(Some("close:"));
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    actions.set_valign(gtk::Align::Center);
    header.pack_end(&actions);
    window.set_titlebar(Some(&header));

    let body = gtk::Box::new(gtk::Orientation::Horizontal, 24);
    body.set_margin_top(28);
    body.set_margin_bottom(28);
    body.set_margin_start(32);
    body.set_margin_end(32);
    let icon = gtk::Image::from_icon_name(icon_name);
    icon.set_pixel_size(96);
    icon.set_valign(gtk::Align::Center);
    body.append(&icon);
    body.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_hexpand(true);
    content.set_valign(gtk::Align::Center);
    body.append(&content);
    window.set_child(Some(&body));

    // Escape closes the dialog, as it does the others.
    let keys = gtk::EventControllerKey::new();
    let closing = window.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape {
            closing.close();
            return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    });
    window.add_controller(keys);

    IconDialog { window, actions, content }
}

/// A heading for the dialog body.
pub(crate) fn dialog_title(text: &str) -> gtk::Label {
    let title = gtk::Label::new(Some(text));
    title.add_css_class("title-2");
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.set_max_width_chars(40);
    title
}

/// A paragraph of explanatory text for the dialog body.
pub(crate) fn dialog_text(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("dim-label");
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_max_width_chars(40);
    label
}
