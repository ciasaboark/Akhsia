use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use crate::ui::workspace::page_layout::common::layout_adapter::PageSetSummary;
use crate::ui::workspace::page_layout::renderer::preview;

/// Width of every page set card.
const CARD_WIDTH_PX: i32 = 210;
/// Height of every page set card.
const CARD_HEIGHT_PX: i32 = 290;

/// Callbacks a page set card reports to its list.
pub(crate) struct PageSetCardActions {
    /// A single click selects the card.
    pub(crate) on_select: Box<dyn Fn(usize)>,
    /// A double click opens the page set in the viewer.
    pub(crate) on_open: Box<dyn Fn(usize)>,
    /// A card was dropped on this one: (dragged index, target index).
    pub(crate) on_reorder: Box<dyn Fn(usize, usize)>,
    /// The card was right-clicked: its index, the card, and where the pointer is on it.
    pub(crate) on_context: Box<dyn Fn(usize, &gtk::Widget, f64, f64)>,
}

/// Builds one selectable, draggable page set card of uniform size.
///
/// The card shows the page set name on top and the first rendered page centered below it.
pub(crate) fn build(
    page_set: &PageSetSummary,
    report_title: &str,
    selected: bool,
    actions: PageSetCardActions,
) -> gtk::Widget {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
    card.set_size_request(CARD_WIDTH_PX, CARD_HEIGHT_PX);
    card.set_halign(gtk::Align::Start);
    card.set_valign(gtk::Align::Start);
    card.add_css_class("page-set-card");
    if selected {
        card.add_css_class("page-set-card-selected");
    }

    let name = gtk::Label::new(Some(&page_set.name));
    name.add_css_class("heading");
    name.set_margin_top(10);
    name.set_margin_start(10);
    name.set_margin_end(10);
    name.set_xalign(0.5);
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    name.set_single_line_mode(true);
    card.append(&name);

    // The preview sits in the middle of the remaining space.
    let preview_host = gtk::Box::new(gtk::Orientation::Vertical, 0);
    preview_host.set_vexpand(true);
    preview_host.set_hexpand(true);
    let thumbnail = preview::build_thumbnail(page_set, report_title);
    thumbnail.set_halign(gtk::Align::Center);
    thumbnail.set_valign(gtk::Align::Center);
    thumbnail.set_vexpand(true);
    thumbnail.set_margin_bottom(10);
    preview_host.append(&thumbnail);
    card.append(&preview_host);

    let index = page_set.index;
    let click = gtk::GestureClick::new();
    let on_select = actions.on_select;
    let on_open = actions.on_open;
    click.connect_released(move |_, presses, _, _| {
        if presses >= 2 {
            on_open(index);
        } else {
            on_select(index);
        }
    });
    card.add_controller(click);

    // A right click opens the card's menu.
    let secondary = gtk::GestureClick::new();
    secondary.set_button(gtk::gdk::BUTTON_SECONDARY);
    let on_context = actions.on_context;
    {
        let card = card.clone();
        secondary.connect_pressed(move |_, _, x, y| on_context(index, card.upcast_ref(), x, y));
    }
    card.add_controller(secondary);

    // Drag a card onto another to move it to that position.
    let drag = gtk::DragSource::new();
    drag.set_actions(gtk::gdk::DragAction::MOVE);
    drag.connect_prepare(move |_, _, _| Some(gtk::gdk::ContentProvider::for_value(&(index as u32).to_value())));
    {
        let card = card.clone();
        drag.connect_drag_begin(move |source, _| {
            let paintable = gtk::WidgetPaintable::new(Some(&card));
            source.set_icon(Some(&paintable), 0, 0);
        });
    }
    card.add_controller(drag);

    let drop = gtk::DropTarget::new(glib::Type::U32, gtk::gdk::DragAction::MOVE);
    let on_reorder = actions.on_reorder;
    drop.connect_drop(move |_, value, _, _| {
        let Ok(from) = value.get::<u32>() else {
            return false;
        };
        on_reorder(from as usize, index);
        true
    });
    card.add_controller(drop);

    card.upcast()
}
