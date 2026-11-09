//! Window shown when a linked image's file can no longer be found.

use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

/// Opens the broken link window. Choosing a card closes it right away and runs that action;
/// closing the window with its own controls cancels.
pub(crate) fn show_broken_link_dialog(
    parent: Option<&gtk::Window>,
    missing_path: &str,
    on_clear: Rc<dyn Fn()>,
    on_pick: Rc<dyn Fn()>,
) {
    let window = gtk::Window::new();
    window.set_title(Some("Image Not Found"));
    window.set_modal(true);
    window.set_transient_for(parent);
    window.set_default_size(520, -1);
    window.set_resizable(false);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 14);
    content.set_margin_top(20);
    content.set_margin_bottom(20);
    content.set_margin_start(22);
    content.set_margin_end(22);

    let heading = gtk::Label::new(Some("The original image can't be loaded."));
    heading.set_xalign(0.0);
    heading.add_css_class("title-4");
    content.append(&heading);
    let path = gtk::Label::new(Some(missing_path));
    path.set_xalign(0.0);
    path.set_wrap(true);
    path.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    path.add_css_class("dim-label");
    content.append(&path);

    let cards = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    cards.set_homogeneous(true);
    cards.set_margin_top(6);
    let choices: [(&str, &str, &str, Rc<dyn Fn()>); 2] = [
        (
            "edit-clear-all-symbolic",
            "Clear the image",
            "Remove the link and leave the widget empty.",
            on_clear,
        ),
        (
            "document-open-symbolic",
            "Pick a different image",
            "Choose another file. The old link stays until you do.",
            on_pick,
        ),
    ];
    for (icon, title, description, action) in choices {
        let card = gtk::Button::new();
        card.add_css_class("card");
        let inner = gtk::Box::new(gtk::Orientation::Vertical, 8);
        inner.set_margin_top(18);
        inner.set_margin_bottom(18);
        inner.set_margin_start(14);
        inner.set_margin_end(14);
        let image = gtk::Image::from_icon_name(icon);
        image.set_pixel_size(40);
        inner.append(&image);
        let title = gtk::Label::new(Some(title));
        title.add_css_class("heading");
        title.set_wrap(true);
        title.set_justify(gtk::Justification::Center);
        inner.append(&title);
        let description = gtk::Label::new(Some(description));
        description.add_css_class("dim-label");
        description.set_wrap(true);
        description.set_justify(gtk::Justification::Center);
        description.set_max_width_chars(24);
        inner.append(&description);
        card.set_child(Some(&inner));
        let window = window.clone();
        card.connect_clicked(move |_| {
            window.close();
            action();
        });
        cards.append(&card);
    }
    content.append(&cards);

    window.set_child(Some(&content));
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let window = window.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape {
                window.close();
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
    }
    window.add_controller(keys);
    window.present();
}
