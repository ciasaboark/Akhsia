//! The window that aligns the selected widget to an edge, corner or the center of the page.

use std::cell::Cell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::icon_dialog::{build_icon_dialog, dialog_text, dialog_title};
use crate::ui::workspace::page_layout::editor::align::{ALIGN_POSITIONS, AlignH, AlignV};

/// The name of one of the nine places, for the tooltip and the screen reader.
fn position_name(vertical: AlignV, horizontal: AlignH) -> &'static str {
    match (vertical, horizontal) {
        (AlignV::Top, AlignH::Left) => "Top left corner",
        (AlignV::Top, AlignH::Center) => "Top edge",
        (AlignV::Top, AlignH::Right) => "Top right corner",
        (AlignV::Middle, AlignH::Left) => "Left edge",
        (AlignV::Middle, AlignH::Center) => "Center",
        (AlignV::Middle, AlignH::Right) => "Right edge",
        (AlignV::Bottom, AlignH::Left) => "Bottom left corner",
        (AlignV::Bottom, AlignH::Center) => "Bottom edge",
        (AlignV::Bottom, AlignH::Right) => "Bottom right corner",
    }
}

/// Shows the Align window. `on_align` runs when Align is pressed, with the chosen place and whether
/// the margins are ignored (so the page edge is used instead of the margin).
pub(crate) fn show_align_widget_dialog(
    parent: Option<&gtk::Window>,
    on_align: impl Fn(AlignV, AlignH, bool) + 'static,
) {
    // A generic icon until the dialog has its own artwork.
    let dialog = build_icon_dialog(parent, "Align Widget", "format-justify-center-symbolic");

    let align = gtk::Button::with_label("Align");
    align.add_css_class("suggested-action");
    dialog.actions.append(&align);

    dialog.content.append(&dialog_title("Align Widget"));
    dialog.content.append(&dialog_text(
        "Choose the corner, edge or center of the page that the widget's edge or corner is placed against.",
    ));

    let ignore_margins = gtk::CheckButton::with_label("Ignore margins");
    ignore_margins.set_tooltip_text(Some("Align to the edge of the page instead of the page margins"));
    dialog.content.append(&ignore_margins);

    // One radio button in each corner, in the middle of each edge, and in the center.
    let grid = gtk::Grid::new();
    grid.set_row_spacing(10);
    grid.set_column_spacing(10);
    grid.set_halign(gtk::Align::Start);
    grid.set_margin_top(4);
    let chosen = Rc::new(Cell::new((AlignV::Middle, AlignH::Center)));
    let mut first: Option<gtk::CheckButton> = None;
    for (index, (vertical, horizontal)) in ALIGN_POSITIONS.into_iter().enumerate() {
        let radio = gtk::CheckButton::new();
        radio.set_tooltip_text(Some(position_name(vertical, horizontal)));
        radio.update_property(&[gtk::accessible::Property::Label(position_name(vertical, horizontal))]);
        match &first {
            Some(group) => radio.set_group(Some(group)),
            None => first = Some(radio.clone()),
        }
        if (vertical, horizontal) == chosen.get() {
            radio.set_active(true);
        }
        {
            let chosen = chosen.clone();
            radio.connect_toggled(move |radio| {
                if radio.is_active() {
                    chosen.set((vertical, horizontal));
                }
            });
        }
        grid.attach(&radio, (index % 3) as i32, (index / 3) as i32, 1, 1);
    }
    dialog.content.append(&grid);

    {
        let window = dialog.window.clone();
        align.connect_clicked(move |_| {
            let (vertical, horizontal) = chosen.get();
            on_align(vertical, horizontal, ignore_margins.is_active());
            window.close();
        });
    }
    dialog.window.present();
}
