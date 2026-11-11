//! The window that aligns the selected widget to an edge, corner or the center of the page.

use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::align_picker::{AlignPicker, PickerGeometry};
use super::icon_dialog::{build_icon_dialog, dialog_text};
use crate::ui::workspace::page_layout::editor::align::{AlignH, AlignV, describe_alignment};

/// Shows the Align window. `on_align` runs when Align is pressed, with the chosen place and whether
/// the margins are ignored (so the page edge is used instead of the margin).
pub(crate) fn show_align_widget_dialog(
    parent: Option<&gtk::Window>,
    geometry: PickerGeometry,
    on_align: impl Fn(AlignV, AlignH, bool) + 'static,
) {
    // A generic icon until the dialog has its own artwork.
    let dialog = build_icon_dialog(parent, "Align Widget", "format-justify-center-symbolic");

    let align = gtk::Button::with_label("Align");
    align.add_css_class("suggested-action");
    dialog.actions.append(&align);

    // The title is in the header bar, so the body starts with a sentence that says where the
    // widget will be put, which follows the choices below it.
    let description = dialog_text("");
    description.set_halign(gtk::Align::Center);
    description.set_justify(gtk::Justification::Center);
    description.set_xalign(0.5);
    dialog.content.append(&description);

    let ignore_margins = gtk::CheckButton::with_label("Ignore margins");
    ignore_margins.set_tooltip_text(Some("Align to the edge of the page instead of the page margins"));
    ignore_margins.set_halign(gtk::Align::Center);
    dialog.content.append(&ignore_margins);

    let picker = AlignPicker::new(geometry);
    dialog.content.append(picker.widget());

    let update_description = {
        let (description, picker, ignore_margins) = (description.clone(), picker.clone(), ignore_margins.clone());
        Rc::new(move || {
            let (vertical, horizontal) = picker.selected();
            description.set_text(&describe_alignment(vertical, horizontal, ignore_margins.is_active()));
        })
    };
    update_description();
    {
        let update = update_description.clone();
        picker.connect_changed(move || update());
    }
    {
        let (picker, update) = (picker.clone(), update_description.clone());
        ignore_margins.connect_toggled(move |check| {
            picker.set_ignore_margins(check.is_active());
            update();
        });
    }

    {
        let (window, picker) = (dialog.window.clone(), picker.clone());
        align.connect_clicked(move |_| {
            let (vertical, horizontal) = picker.selected();
            on_align(vertical, horizontal, ignore_margins.is_active());
            window.close();
        });
    }
    dialog.window.present();
}
