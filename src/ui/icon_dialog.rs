//! The shape shared by the application's small dialogs: a header bar with Cancel at the left and
//! the action at the right, and a body with artwork on the left, a vertical divider, and the
//! content on the right.
//!
//! It follows the overlay cards for no data and a failed refresh.

use relm4::gtk;
use relm4::gtk::prelude::*;

/// Artwork for the Delete Widget confirmation.
pub(crate) const DELETE_WIDGET_ARTWORK: &[u8] = include_bytes!("../../assets/delete-widget.png");
/// Artwork for the Align Widget dialog.
pub(crate) const PAGE_ALIGN_ARTWORK: &[u8] = include_bytes!("../../assets/page-align.png");
/// Artwork for the warning about a report whose connection is not defined.
pub(crate) const MISSING_CONNECTION_ARTWORK: &[u8] = include_bytes!("../../assets/missing-connection.png");
/// Artwork for the warning about unsaved changes to a report.
pub(crate) const UNSAVED_REPORT_ARTWORK: &[u8] = include_bytes!("../../assets/unsaved-report.png");
/// How large the artwork is shown, in pixels.
const ARTWORK_SIZE_PX: i32 = 96;
/// The space around the artwork in a dialog, in pixels, so it does not look hemmed in.
const ARTWORK_PADDING_PX: i32 = 16;

/// The parts of a dialog built by `build_icon_dialog`, for the caller to fill in.
pub(crate) struct IconDialog {
    /// The window itself.
    pub(crate) window: gtk::Window,
    /// The right end of the header bar, where the action controls go.
    pub(crate) actions: gtk::Box,
    /// The area to the right of the divider.
    pub(crate) content: gtk::Box,
}

/// Builds a modal dialog with the given title and artwork (PNG bytes), over `parent`.
pub(crate) fn build_icon_dialog(parent: Option<&gtk::Window>, title: &str, artwork: &'static [u8]) -> IconDialog {
    let window = gtk::Window::new();
    window.set_title(Some(title));
    window.set_modal(true);
    window.set_transient_for(parent);
    window.set_resizable(false);
    window.set_default_width(580);

    let header = gtk::HeaderBar::new();
    // Cancel at the left, the title, and the action at the right.
    crate::ui::dialog_header::add_cancel_closing(&header, &window);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    actions.set_valign(gtk::Align::Center);
    header.pack_end(&actions);
    window.set_titlebar(Some(&header));

    let body = gtk::Box::new(gtk::Orientation::Horizontal, 24);
    body.set_margin_top(28);
    body.set_margin_bottom(28);
    body.set_margin_start(32);
    body.set_margin_end(32);
    let icon = artwork_image(artwork);
    icon.set_margin_top(ARTWORK_PADDING_PX);
    icon.set_margin_bottom(ARTWORK_PADDING_PX);
    icon.set_margin_start(ARTWORK_PADDING_PX);
    icon.set_margin_end(ARTWORK_PADDING_PX);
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

/// The artwork as an image of the size the dialogs show it at. Artwork that does not decode, which
/// the bundled files should never do, leaves an empty image instead of failing the dialog.
pub(crate) fn artwork_image(artwork: &'static [u8]) -> gtk::Image {
    let icon = gtk::Image::new();
    if let Ok(texture) = gtk::gdk::Texture::from_bytes(&gtk::glib::Bytes::from_static(artwork)) {
        icon.set_paintable(Some(&texture));
    }
    icon.set_pixel_size(ARTWORK_SIZE_PX);
    icon.set_valign(gtk::Align::Center);
    icon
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

/// A paragraph of the dialog's main message, in the normal text color.
pub(crate) fn dialog_message(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_max_width_chars(40);
    label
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
