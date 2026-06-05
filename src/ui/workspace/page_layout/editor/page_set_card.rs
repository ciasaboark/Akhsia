use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::ui::workspace::page_layout::common::layout_adapter::{page_setup_label, PageSetSummary};
use crate::ui::workspace::page_layout::renderer::preview;

/// Builds one selectable page set card for the top-level browser.
pub(crate) fn build(
    page_set: &PageSetSummary,
    report_title: &str,
    selected: bool,
    on_select: impl Fn(usize) + 'static,
    on_edit: impl Fn(usize) + 'static,
    on_delete: impl Fn(usize) + 'static,
) -> gtk::Widget {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    card.set_halign(gtk::Align::Start);
    card.set_valign(gtk::Align::Start);
    card.add_css_class("page-set-card");
    if selected {
        card.add_css_class("page-set-card-selected");
    }

    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.set_margin_top(10);
    content.set_margin_bottom(10);
    content.set_margin_start(10);
    content.set_margin_end(10);

    content.append(&preview::build_thumbnail(page_set, report_title));

    let name = gtk::Label::new(Some(&page_set.name));
    name.add_css_class("heading");
    name.set_xalign(0.0);
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    content.append(&name);

    let query = gtk::Label::new(Some(&format!("Query: {}", page_set.query_name)));
    query.set_xalign(0.0);
    query.set_ellipsize(gtk::pango::EllipsizeMode::End);
    content.append(&query);

    let page = gtk::Label::new(Some(&page_setup_label(&page_set.setup)));
    page.add_css_class("caption");
    page.set_xalign(0.0);
    content.append(&page);

    let overlay = gtk::Overlay::new();
    overlay.set_halign(gtk::Align::Start);
    overlay.set_valign(gtk::Align::Start);
    overlay.set_child(Some(&content));

    if selected {
        let edit_button = circular_icon_button("document-edit-symbolic", "Edit page set");
        edit_button.set_halign(gtk::Align::End);
        edit_button.set_valign(gtk::Align::Start);
        edit_button.set_margin_top(6);
        edit_button.set_margin_end(6);
        let page_set_index = page_set.index;
        edit_button.connect_clicked(move |_| {
            on_edit(page_set_index);
        });
        overlay.add_overlay(&edit_button);

        let delete_button = circular_icon_button("user-trash-symbolic", "Delete page set");
        delete_button.add_css_class("destructive-action");
        delete_button.set_halign(gtk::Align::Start);
        delete_button.set_valign(gtk::Align::End);
        delete_button.set_margin_bottom(6);
        delete_button.set_margin_start(6);
        let page_set_index = page_set.index;
        delete_button.connect_clicked(move |_| {
            on_delete(page_set_index);
        });
        overlay.add_overlay(&delete_button);
    }

    card.append(&overlay);

    let page_set_index = page_set.index;
    let select_gesture = gtk::GestureClick::new();
    select_gesture.connect_released(move |_, _, _, _| {
        on_select(page_set_index);
    });
    card.add_controller(select_gesture);

    card.upcast()
}

/// Builds one compact circular icon button for page-set card corner actions.
fn circular_icon_button(icon_name: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::from_icon_name(icon_name);
    button.add_css_class("page-set-corner-action");
    button.set_tooltip_text(Some(tooltip));
    button
}
