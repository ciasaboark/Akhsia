//! The shape shared by the application's small dialogs: a header bar with Cancel at the left and
//! the action at the right, and a body with artwork on the left, a vertical divider, and the
//! content on the right.
//!
//! It follows the overlay cards for no data and a failed refresh.

use relm4::gtk;
use relm4::gtk::prelude::*;

/// Artwork for the Delete Widget confirmation.
pub(crate) const DELETE_WIDGET_ARTWORK: &[u8] = include_bytes!("../../assets/delete-widget.png");
/// Artwork for the Delete Page Set confirmation.
pub(crate) const DELETE_PAGE_SET_ARTWORK: &[u8] = include_bytes!("../../assets/page-set-delete.png");
/// Artwork for the Delete Template confirmation.
pub(crate) const DELETE_TEMPLATE_ARTWORK: &[u8] = include_bytes!("../../assets/page-set-template-delete.png");
/// Artwork for the Delete Connection confirmation.
pub(crate) const DELETE_CONNECTION_ARTWORK: &[u8] = include_bytes!("../../assets/database-delete.png");
/// Artwork for the Delete Query confirmation.
pub(crate) const DELETE_QUERY_ARTWORK: &[u8] = include_bytes!("../../assets/query-delete.png");
/// Temporary artwork for changing the query assigned to a table.
// TODO: Replace with dedicated Change Query artwork when available.
pub(crate) const CHANGE_QUERY_ARTWORK: &[u8] = include_bytes!("../../assets/query-info-warn.png");
/// Artwork for the Delete Prompt confirmation.
pub(crate) const DELETE_PROMPT_ARTWORK: &[u8] = include_bytes!("../../assets/prompt-delete.png");
/// Artwork for discarding unsaved edits in the report editor.
pub(crate) const DISCARD_CHANGES_ARTWORK: &[u8] = include_bytes!("../../assets/discard-changes.png");
/// Artwork for the Align Widget dialog.
pub(crate) const PAGE_ALIGN_ARTWORK: &[u8] = include_bytes!("../../assets/page-align.png");
/// Artwork for the warning about a report whose connection is not defined.
pub(crate) const MISSING_CONNECTION_ARTWORK: &[u8] = include_bytes!("../../assets/missing-connection.png");
/// Artwork for the warning about unsaved changes to a report.
pub(crate) const UNSAVED_REPORT_ARTWORK: &[u8] = include_bytes!("../../assets/unsaved-report.png");
/// How large the artwork is shown, in pixels.
const ARTWORK_SIZE_PX: i32 = 128;
/// The artwork uses the former 16 px padding on each side, keeping its total footprint at 128 px.
const ARTWORK_PADDING_PX: i32 = 0;

/// The parts of a dialog built by `build_icon_dialog`, for the caller to fill in.
pub(crate) struct IconDialog {
    /// The window itself.
    pub(crate) window: gtk::Window,
    /// The header's Cancel button, available for choosing safe initial keyboard focus.
    pub(crate) cancel: gtk::Button,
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
    let cancel = crate::ui::dialog_header::add_cancel_closing(&header, &window);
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

    IconDialog { window, cancel, actions, content }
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

/// Builds an irreversible deletion confirmation with the supplied artwork. Names are escaped
/// before adding bold markup so user-defined names remain literal text.
pub(crate) fn build_delete_dialog(
    title: &str,
    item_kind: &str,
    name: &str,
    artwork: &'static [u8],
    on_confirm: impl Fn() + 'static,
) -> IconDialog {
    let dialog = build_icon_dialog(None, title, artwork);
    let question = dialog_question("");
    question.set_markup(&format!(
        "Delete {item_kind} <b>{}</b>?",
        gtk::glib::markup_escape_text(name),
    ));
    dialog.content.append(&question);
    dialog.content.append(&dialog_text("This action cannot be undone."));
    let delete = gtk::Button::with_label("Delete");
    delete.add_css_class("destructive-action");
    dialog.actions.append(&delete);
    let window = dialog.window.clone();
    delete.connect_clicked(move |_| {
        window.close();
        on_confirm();
    });
    dialog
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

/// A leading question at Title 4's relative size, retaining normal weight so inline subjects
/// can stand out in bold without making the entire sentence bold.
pub(crate) fn dialog_question(text: &str) -> gtk::Label {
    let label = dialog_message(text);
    label.add_css_class("akh-dialog-question");
    let provider = gtk::CssProvider::new();
    provider.load_from_data(".akh-dialog-question { font-size: 118%; font-weight: normal; }");
    label.style_context().add_provider(&provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    label
}

/// A separate subject list at Title 3 size and weight, with normal text contrast.
pub(crate) fn dialog_subjects(text: &str) -> gtk::Label {
    let label = dialog_message(text);
    label.add_css_class("title-3");
    label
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
