//! The overlay card shown over a table report that has no data yet.

use relm4::gtk;
use relm4::gtk::prelude::*;

/// Builds the card that says no data has been fetched, with a Refresh button.
///
/// Refresh asks for the report's prompts if they have not been answered yet, and otherwise starts
/// fetching the data. The icon is the database icon bundled with the application.
pub(crate) fn build_no_data_card(on_refresh: impl Fn() + 'static) -> gtk::Frame {
    let card = gtk::Frame::new(None);
    card.add_css_class("card");
    card.add_css_class("akh-overlay-card");

    let content = gtk::Box::new(gtk::Orientation::Horizontal, 24);
    content.set_margin_top(28);
    content.set_margin_bottom(28);
    content.set_margin_start(32);
    content.set_margin_end(32);

    let icon = gtk::Image::from_icon_name("widget-database-name-symbolic");
    icon.set_pixel_size(96);
    icon.set_valign(gtk::Align::Center);
    icon.add_css_class("dim-label");
    content.append(&icon);
    content.append(&gtk::Separator::new(gtk::Orientation::Vertical));

    let text = gtk::Box::new(gtk::Orientation::Vertical, 12);
    text.set_valign(gtk::Align::Center);
    let title = gtk::Label::new(Some("No data has been fetched yet."));
    title.add_css_class("title-2");
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.set_max_width_chars(36);
    let detail = gtk::Label::new(Some("Refresh to load the data for this query."));
    detail.add_css_class("dim-label");
    detail.set_xalign(0.0);
    detail.set_wrap(true);
    detail.set_max_width_chars(36);
    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_margin_top(8);
    let refresh = gtk::Button::with_label("Refresh");
    refresh.add_css_class("suggested-action");
    refresh.connect_clicked(move |_| on_refresh());
    footer.append(&refresh);
    text.append(&title);
    text.append(&detail);
    text.append(&footer);
    content.append(&text);

    card.set_child(Some(&content));
    card
}
